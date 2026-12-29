// "Auf diesem Gerät angemeldet bleiben": the master key normally only lives in
// sessionStorage and is gone with the tab. If the user opts in, it is also kept
// in IndexedDB, encrypted with a non-extractable WebCrypto key. The password is
// never stored.
import {
    isSavedUserTokenMismatch,
    savedLocalUser,
} from "ente-accounts/services/accounts-db";
import {
    masterKeyFromSession,
    saveMasterKeyInSessionAndSafeStore,
} from "ente-accounts/services/prelogin-session";
import log from "ente-base/log";
import { haveMasterKeyInSession } from "ente-base/session-storage";
import { savedAuthToken } from "ente-base/token";
import { deleteDB, openDB } from "idb";
import { bounded } from "./bounded";

const dayMs = 24 * 60 * 60 * 1000;

/** The session ends after this long without use ... */
export const rememberIdleMs = 30 * dayMs;
/** ... and at the latest this long after the password was entered. */
export const rememberMaxMs = 90 * dayMs;

// In localStorage, so that logout (which clears it) also ends the opt in. The
// value is the time of the opt in, which happens on the password page. Only the
// password page sets it, so a long open tab cannot extend the 90 days.
const sinceKey = "unlimited.rememberSince";

const dbName = "unlimited-remember";
const storeName = "session";
const recordKey = "current";

interface RememberedSession {
    userID: number;
    since: number;
    lastUsedAt: number;
    key: CryptoKey;
    iv: Uint8Array<ArrayBuffer>;
    data: ArrayBuffer;
}

const openRememberDB = () =>
    openDB(dbName, 1, {
        upgrade(db) {
            db.createObjectStore(storeName);
        },
    });

const withDB = async <T>(
    f: (db: Awaited<ReturnType<typeof openRememberDB>>) => Promise<T>,
) => {
    const db = await openRememberDB();
    try {
        return await f(db);
    } finally {
        db.close();
    }
};

const readRecord = () =>
    withDB(
        (db) =>
            db.get(storeName, recordKey) as Promise<
                RememberedSession | undefined
            >,
    );

const writeRecord = (record: RememberedSession) =>
    withDB((db) => db.put(storeName, record, recordKey));

const savedSince = () => {
    const since = Number(localStorage.getItem(sinceKey) ?? "");
    return since > 0 ? since : undefined;
};

export const isRememberSessionEnabled = () => savedSince() !== undefined;

/** Remove the stored key and the opt in. Never throws and never hangs. */
export const forgetRememberedSession = async () => {
    try {
        // Without the opt in, the stored key is never used again.
        localStorage.removeItem(sinceKey);
        await bounded("deleting the remembered session", deleteDB(dbName));
    } catch (e) {
        log.warn("Failed to forget remembered session", e);
    }
};

export const setRememberSessionEnabled = async (enabled: boolean) => {
    if (enabled) localStorage.setItem(sinceKey, String(Date.now()));
    else await forgetRememberedSession();
};

const isExpired = (since: number, lastUsedAt: number, now: number) =>
    now - since >= rememberMaxMs || now - lastUsedAt >= rememberIdleMs;

/**
 * Store the master key of the logged in user if they opted in. Also counts as
 * a use of the session. Never throws.
 */
export const rememberSession = async (userID: number, masterKey: string) => {
    try {
        const since = savedSince();
        if (!since || savedLocalUser()?.id !== userID) return;

        const now = Date.now();
        const previous = await readRecord();
        const lastUsedAt =
            previous?.userID === userID && previous.since === since
                ? previous.lastUsedAt
                : now;
        if (isExpired(since, lastUsedAt, now)) {
            await forgetRememberedSession();
            return;
        }

        const key = await crypto.subtle.generateKey(
            { name: "AES-GCM", length: 256 },
            false,
            ["encrypt", "decrypt"],
        );
        const iv = crypto.getRandomValues(new Uint8Array(12));
        const data = await crypto.subtle.encrypt(
            { name: "AES-GCM", iv },
            key,
            new TextEncoder().encode(masterKey),
        );
        // A logout may have happened meanwhile.
        if (savedSince() !== since) return;
        await writeRecord({ userID, since, lastUsedAt: now, key, iv, data });
    } catch (e) {
        log.warn("Failed to remember session", e);
    }
};

/**
 * If there is a valid remembered session for the logged in user, put its master
 * key into sessionStorage. Anything stale is deleted. Never throws.
 */
export const restoreRememberedSession = async () => {
    try {
        const userID = savedLocalUser()?.id;
        if (haveMasterKeyInSession()) {
            const masterKey = await masterKeyFromSession();
            if (userID !== undefined && masterKey)
                await rememberSession(userID, masterKey);
            return;
        }

        const since = savedSince();
        if (!since) {
            await forgetRememberedSession();
            return;
        }

        const record = await readRecord();
        // Opted in, but the login is not complete yet (e.g. second factor).
        if (!record) return;

        const now = Date.now();
        if (
            record.userID !== userID ||
            record.since !== since ||
            isExpired(since, record.lastUsedAt, now) ||
            !(await savedAuthToken()) ||
            (await isSavedUserTokenMismatch())
        ) {
            await forgetRememberedSession();
            return;
        }

        const masterKey = new TextDecoder().decode(
            await crypto.subtle.decrypt(
                { name: "AES-GCM", iv: record.iv },
                record.key,
                record.data,
            ),
        );
        await saveMasterKeyInSessionAndSafeStore(masterKey);
        await writeRecord({ ...record, lastUsedAt: now });
    } catch (e) {
        log.warn("Failed to restore remembered session", e);
    }
};
