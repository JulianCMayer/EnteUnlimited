import log from "ente-base/log";

/**
 * Wait for `work`, but never longer than `ms`, and never throw.
 *
 * Safari on iOS can leave IndexedDB requests unanswered forever (and a request
 * without a timeout can hang too), so nothing the user is waiting for may
 * depend on them.
 */
export const bounded = async (
    label: string,
    work: Promise<unknown>,
    ms = 3000,
) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const timeout = new Promise<never>((_, reject) => {
        timer = setTimeout(
            () => reject(new Error(`Timed out after ${ms} ms`)),
            ms,
        );
    });
    try {
        await Promise.race([work, timeout]);
    } catch (e) {
        log.warn(`Giving up on ${label}`, e);
    } finally {
        clearTimeout(timer);
    }
};
