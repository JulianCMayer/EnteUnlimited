import {
    folderContents,
    moveFolder,
    nextCollectionIDs,
    parseFolderPaths,
    readFolderPaths,
} from "@/unlimited/folder-paths";
import { describe, expect, it } from "vitest";

describe("folder paths", () => {
    it("parses one path per line", () => {
        expect(parseFolderPaths(" Tax /2026/\n\nHouse\nTax/2026")).toEqual([
            ["Tax", "2026"],
            ["House"],
        ]);
    });

    it("ignores malformed stored values", () => {
        expect(readFolderPaths("Tax")).toEqual([]);
        expect(readFolderPaths([["Tax"], [], [1], "x"])).toEqual([["Tax"]]);
    });

    it("lists sub-folders and documents of a folder", () => {
        const receipt = {
            folderPaths: [
                ["Tax", "2026"],
                ["House", "2026"],
            ],
        };
        const letter = { folderPaths: [["Tax"]] };
        const loose = {};
        const items = [receipt, letter, loose];

        expect(folderContents(items, [])).toEqual({
            subfolders: [
                { name: "House", count: 1 },
                { name: "Tax", count: 2 },
            ],
            documents: [loose],
        });
        expect(folderContents(items, ["Tax"])).toEqual({
            subfolders: [{ name: "2026", count: 1 }],
            documents: [letter],
        });
    });

    it("moves a folder with everything below it", () => {
        expect(
            moveFolder(
                [["Tax", "2026", "Receipts"], ["Taxi"]],
                ["Tax"],
                ["Money", "Tax"],
            ),
        ).toEqual([["Money", "Tax", "2026", "Receipts"], ["Taxi"]]);
    });

    it("keeps collections that did not come from the old paths", () => {
        const names = new Map([
            [1, "Tax"],
            [2, "2026"],
            [3, "Holiday"],
        ]);
        expect(
            nextCollectionIDs({
                currentIDs: [1, 2, 3, 9],
                collectionName: (id) => names.get(id),
                oldPaths: [["Tax", "2026"]],
                newPaths: [["House", "2026"]],
                newFolderIDs: [4, 2],
            }),
        ).toEqual([2, 3, 9, 4]);
    });
});
