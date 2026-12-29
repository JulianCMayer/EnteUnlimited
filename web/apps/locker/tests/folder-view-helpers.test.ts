import { describe, expect, it } from "vitest";
import type { LockerCollection, LockerItem } from "../src/types";
import { previewType } from "../src/unlimited/file-preview";
import { matchesQuery, sortDocuments } from "../src/unlimited/folder-sort";
import { sharedFolders, sharedRoot } from "../src/unlimited/shared-folders";

const file = (id: number, name: string, fileSize: number, updatedAt: number) =>
    ({
        id,
        type: "file",
        data: { name, fileSize },
        collectionID: 1,
        collectionIDs: [1],
        updatedAt,
    }) as LockerItem;

describe("sortDocuments", () => {
    const items = [
        file(1, "b10.pdf", 5, 3),
        file(2, "b9.txt", 50, 2),
        file(3, "a.pdf", 500, 1),
    ];
    const ids = (key: "name" | "date" | "size" | "type", descending = false) =>
        sortDocuments(items, { key, descending }).map(({ id }) => id);

    it("orders by each key", () => {
        expect(ids("name")).toEqual([3, 2, 1]);
        expect(ids("date", true)).toEqual([1, 2, 3]);
        expect(ids("size")).toEqual([1, 2, 3]);
        expect(ids("type")).toEqual([3, 1, 2]);
    });
});

describe("matchesQuery", () => {
    it("needs every word, in any order and case", () => {
        expect(matchesQuery("Tax return 2026", "2026 TAX")).toBe(true);
        expect(matchesQuery("Tax return 2026", "tax 2025")).toBe(false);
    });
});

describe("sharedFolders", () => {
    const collection = (id: number, name: string, owner: number) =>
        ({
            id,
            name,
            type: "folder",
            owner: { id: owner, email: `u${owner}@example.org` },
        }) as LockerCollection;

    it("groups the folders of others by owner and leaves own ones out", () => {
        const folders = sharedFolders(
            [collection(1, "Mine", 7), collection(2, "Tax / 2026", 8)],
            7,
        );
        expect(folders.map((f) => f.path)).toEqual([
            [sharedRoot],
            [sharedRoot, "u8@example.org"],
            [sharedRoot, "u8@example.org", "Tax"],
            [sharedRoot, "u8@example.org", "Tax", "2026"],
        ]);
        expect(folders.at(-1)!.collectionIDs).toEqual([2]);
    });
});

describe("previewType", () => {
    it("never treats a file as a page or script", () => {
        expect(previewType("a.PDF")).toEqual(["pdf", "application/pdf"]);
        expect(previewType("a.html")).toBeUndefined();
        expect(previewType("a.svg")).toBeUndefined();
    });
});
