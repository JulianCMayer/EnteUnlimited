import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
    forgetRememberedSession,
    rememberIdleMs,
    rememberMaxMs,
    rememberSession,
    restoreRememberedSession,
    setRememberSessionEnabled,
} from "../src/unlimited/remember-session";

const state = vi.hoisted(() => {
    const initial: {
        db: Map<string, unknown>;
        userID?: number;
        token?: string;
        sessionKey?: string;
    } = { db: new Map() };
    return initial;
});

vi.mock("idb", () => ({
    openDB: () =>
        Promise.resolve({
            get: (_: string, k: string) => Promise.resolve(state.db.get(k)),
            put: (_: string, v: unknown, k: string) =>
                Promise.resolve(state.db.set(k, v)),
            close: vi.fn(),
        }),
    deleteDB: () => {
        state.db.clear();
        return Promise.resolve();
    },
}));
vi.mock("ente-accounts/services/accounts-db", () => ({
    savedLocalUser: () =>
        state.userID === undefined ? undefined : { id: state.userID },
    isSavedUserTokenMismatch: () => Promise.resolve(false),
}));
vi.mock("ente-accounts/services/prelogin-session", () => ({
    masterKeyFromSession: () => Promise.resolve(state.sessionKey),
    saveMasterKeyInSessionAndSafeStore: (k: string) => {
        state.sessionKey = k;
        return Promise.resolve();
    },
}));
vi.mock("ente-base/session-storage", () => ({
    haveMasterKeyInSession: () => !!state.sessionKey,
}));
vi.mock("ente-base/token", () => ({
    savedAuthToken: () => Promise.resolve(state.token),
}));
vi.mock("ente-base/log", () => ({ default: { warn: vi.fn() } }));

const start = Date.UTC(2027, 0, 1);
const after = (ms: number) => vi.setSystemTime(Date.now() + ms);
const day = 24 * 60 * 60 * 1000;

/** A new tab or a restarted browser: sessionStorage is empty. */
const newTab = async (): Promise<string | undefined> => {
    state.sessionKey = undefined;
    await restoreRememberedSession();
    return state.sessionKey;
};

const login = async () => {
    await setRememberSessionEnabled(true);
    await rememberSession(1, "made-up-master-key");
};

beforeEach(() => {
    const storage = new Map<string, string>();
    vi.stubGlobal("localStorage", {
        getItem: (k: string) => storage.get(k) ?? null,
        setItem: (k: string, v: string) => storage.set(k, v),
        removeItem: (k: string) => storage.delete(k),
    });
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(start);
    state.db.clear();
    Object.assign(state, { userID: 1, token: "token", sessionKey: undefined });
});

afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
});

test("nothing is stored without the opt in", async () => {
    await rememberSession(1, "made-up-master-key");
    expect(state.db.size).toBe(0);
    expect(await newTab()).toBeUndefined();
});

test("the key is restored, and only stored encrypted", async () => {
    await login();
    const record = state.db.get("current") as {
        key: CryptoKey;
        data: ArrayBuffer;
    };
    expect(record.key.extractable).toBe(false);
    expect(new TextDecoder().decode(record.data)).not.toContain("made-up");
    expect(await newTab()).toBe("made-up-master-key");
});

test("ends after 30 days without use", async () => {
    await login();
    after(rememberIdleMs - day);
    expect(await newTab()).toBe("made-up-master-key");
    after(rememberIdleMs);
    expect(await newTab()).toBeUndefined();
    expect(state.db.size).toBe(0);
});

test("ends 90 days after the login despite regular use", async () => {
    await login();
    for (let used = 20 * day; used < rememberMaxMs; used += 20 * day) {
        after(20 * day);
        expect(await newTab()).toBe("made-up-master-key");
    }
    after(20 * day);
    expect(await newTab()).toBeUndefined();
    // A tab that still has the key cannot start a new period.
    await rememberSession(1, "made-up-master-key");
    expect(state.db.size).toBe(0);
});

test.each([
    ["another user", { userID: 2 }],
    ["no user", { userID: undefined }],
    ["no token", { token: undefined }],
])("is discarded for %s", async (_, change) => {
    await login();
    Object.assign(state, change);
    expect(await newTab()).toBeUndefined();
    expect(state.db.size).toBe(0);
});

test("logout removes the key and the opt in", async () => {
    await login();
    await forgetRememberedSession();
    expect(state.db.size).toBe(0);
    await rememberSession(1, "made-up-master-key");
    expect(state.db.size).toBe(0);
});
