import { searchCollections } from "@/unlimited/collection-search";
import { describe, expect, it } from "vitest";

const entries = [
    { name: "Tax 2026", selected: false },
    { name: "House", selected: false },
    { name: "Car", selected: true },
];

const names = (query: string) =>
    searchCollections(
        entries,
        query,
        (entry) => entry.name,
        (entry) => entry.selected,
    ).map((entry) => entry.name);

describe("collection search", () => {
    it("shows everything without a query", () => {
        expect(names("  ")).toEqual(["Tax 2026", "House", "Car"]);
    });

    it("matches all words in any order, ignoring case", () => {
        expect(names("2026 tAx")).toEqual(["Tax 2026", "Car"]);
    });

    it("keeps selected collections visible", () => {
        expect(names("nothing")).toEqual(["Car"]);
    });
});
