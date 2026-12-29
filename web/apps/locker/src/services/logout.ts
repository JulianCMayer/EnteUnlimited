import { savedLocalUser } from "ente-accounts/services/accounts-db";
import {
    accountLogout,
    logoutClearStateAgain,
} from "ente-accounts/services/logout";
import log from "ente-base/log";
import { clearSessionStorage } from "ente-base/session-storage";
import { logoutContacts } from "ente-contacts";
import { bounded } from "../unlimited/bounded";
import { forgetRememberedSession } from "../unlimited/remember-session";
import { clearAuthenticatedSession } from "./authenticated-session";
import { clearLockerCache } from "./locker-cache";
import { clearLockerDB } from "./locker-db";

export const lockerLogout = async () => {
    const ignoreError = (label: string, error: unknown) =>
        log.error(`Ignoring error during logout (${label})`, error);

    log.info("logout (locker)");

    const userID = savedLocalUser()?.id;

    // Session

    try {
        clearAuthenticatedSession();
    } catch (error) {
        ignoreError("Authenticated session", error);
    }

    await forgetRememberedSession();

    // Remote logout and clear state

    // Every wait is bounded: logging out must always end on the login page.
    await bounded("account logout", accountLogout(), 10_000);

    // Locker services

    try {
        if (userID !== undefined) {
            await bounded("deleting the Locker DB", clearLockerDB(userID));
        }
    } catch (error) {
        ignoreError("Locker DB", error);
    }

    try {
        clearLockerCache();
    } catch (error) {
        ignoreError("Locker in-memory cache", error);
    }

    try {
        logoutContacts();
    } catch (error) {
        ignoreError("Contacts", error);
    }

    // Final sweep and reload

    await bounded("logout sweep", logoutClearStateAgain());
    // In case the account logout above was cut off before it got here.
    try {
        clearSessionStorage();
    } catch (error) {
        ignoreError("Session storage", error);
    }
    try {
        localStorage.clear();
    } catch (error) {
        ignoreError("Local storage", error);
    }
    window.location.replace("/login");
};
