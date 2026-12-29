import { getItemTitle, type LockerItem } from "@/types";
import type { Folder } from "./folder-paths";

export type SortKey = "name" | "date" | "size" | "type";

export interface Sort {
    key: SortKey;
    descending: boolean;
}

export const sortKeys: SortKey[] = ["name", "date", "size", "type"];

export const itemSize = (item: LockerItem) =>
    item.type === "file" && "fileSize" in item.data
        ? item.data.fileSize
        : undefined;

const extension = (item: LockerItem) => {
    if (item.type !== "file") return item.type;
    const title = getItemTitle(item);
    const dot = title.lastIndexOf(".");
    return dot > 0 ? title.slice(dot + 1).toLowerCase() : "";
};

const compareNames = (a: string, b: string) =>
    a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" });

export const sortDocuments = (
    items: LockerItem[],
    { key, descending }: Sort,
) => {
    const byName = (a: LockerItem, b: LockerItem) =>
        compareNames(getItemTitle(a), getItemTitle(b));
    const compare = {
        name: byName,
        date: (a: LockerItem, b: LockerItem) =>
            (a.updatedAt ?? 0) - (b.updatedAt ?? 0),
        size: (a: LockerItem, b: LockerItem) =>
            (itemSize(a) ?? 0) - (itemSize(b) ?? 0),
        type: (a: LockerItem, b: LockerItem) =>
            compareNames(extension(a), extension(b)),
    }[key];
    const sign = descending ? -1 : 1;
    return [...items].sort((a, b) => sign * compare(a, b) || byName(a, b));
};

/** Folders have no date or size of their own, so they only follow names. */
export const sortFolders = (folders: Folder[], { key, descending }: Sort) => {
    const sign = key === "name" && descending ? -1 : 1;
    return [...folders].sort(
        (a, b) => sign * compareNames(a.path.at(-1)!, b.path.at(-1)!),
    );
};

/** Whether every word of the query occurs in the text. */
export const matchesQuery = (text: string, query: string) => {
    const haystack = text.toLocaleLowerCase();
    return query
        .toLocaleLowerCase()
        .split(/\s+/)
        .every((word) => haystack.includes(word));
};
