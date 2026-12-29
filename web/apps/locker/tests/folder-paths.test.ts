import {
    addDocument,
    buildFolders,
    folderNameProblem,
    folderPathOfName,
    foldersOfDocument,
    membershipPaths,
    moveDocument,
    renamePaths,
    subfoldersOf,
} from "@/unlimited/folder-paths";
import { intoFolder } from "@/unlimited/folder-upload";
import { describe, expect, it } from "vitest";

const folders = buildFolders([
    { id: 1, name: "Tax" },
    { id: 2, name: "Tax / 2026" },
    { id: 3, name: "House / 2026" },
    { id: 4, name: "A/B" },
]);

describe("folder paths", () => {
    it("splits only at a spaced slash", () => {
        expect(folderPathOfName("Tax /  2026 ")).toEqual(["Tax", "2026"]);
        expect(folderPathOfName("A/B")).toEqual(["A/B"]);
        expect(folderNameProblem("a/b")).toBe("slash");
        expect(folderNameProblem(" ")).toBe("empty");
    });

    it("builds a tree with implied parents", () => {
        expect(subfoldersOf(folders, []).map((f) => f.path)).toEqual([
            ["A/B"],
            ["House"],
            ["Tax"],
        ]);
        expect(subfoldersOf(folders, ["House"])[0]!.collectionIDs).toEqual([3]);
    });

    it("shows a document in its deepest folders only", () => {
        expect(foldersOfDocument(folders, [1, 2, 3, 99])).toEqual([
            ["House", "2026"],
            ["Tax", "2026"],
        ]);
    });

    it("moves out of the open folder and keeps the other places", () => {
        const current = [
            ["House", "2026"],
            ["Tax", "2026"],
        ];
        expect(moveDocument(current, ["Tax"], ["Car"])).toEqual([
            ["House", "2026"],
            ["Car"],
        ]);
        expect(moveDocument(current, [], ["Car"])).toEqual([["Car"]]);
        expect(moveDocument([["Tax"]], ["Tax"], [])).toEqual([]);
        expect(addDocument([["Tax"]], ["Tax", "2026"])).toEqual([
            ["Tax", "2026"],
        ]);
    });

    it("renames a folder with everything below", () => {
        expect(
            renamePaths([["Tax", "2026"], ["Taxi"]], ["Tax"], ["Money"]),
        ).toEqual([["Money", "2026"], ["Taxi"]]);
    });

    it("requires membership in every folder above", () => {
        expect(membershipPaths([["Tax", "2026"], ["Tax"]])).toEqual([
            ["Tax"],
            ["Tax", "2026"],
        ]);
    });
});

describe("uploading into folders", () => {
    const file = new File(["x"], "a.pdf");

    it("keeps the directories below the open folder", () => {
        const [item] = intoFolder(
            [
                {
                    file,
                    relativePath: "Trip/Bills/a.pdf",
                    suggestedCollectionNames: ["Trip", "Bills"],
                },
            ],
            ["Tax"],
        );
        expect(item!.suggestedCollectionNames).toEqual([
            "Tax",
            "Tax / Trip",
            "Tax / Trip / Bills",
        ]);
    });

    it("leaves a single file at the top level without a folder", () => {
        const [item] = intoFolder([{ file, suggestedCollectionNames: [] }], []);
        expect(item!.suggestedCollectionNames).toEqual([]);
    });
});
