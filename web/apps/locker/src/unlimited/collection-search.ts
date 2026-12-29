/**
 * Narrow a list of collections by name. Selected ones stay visible, so that a
 * search never hides what is currently chosen.
 */
export const searchCollections = <T>(
    entries: T[],
    query: string,
    name: (entry: T) => string,
    isSelected: (entry: T) => boolean,
): T[] => {
    const words = query.trim().toLocaleLowerCase().split(/\s+/);
    return entries.filter((entry) => {
        if (isSelected(entry)) return true;
        const lower = name(entry).toLocaleLowerCase();
        return words.every((word) => lower.includes(word));
    });
};
