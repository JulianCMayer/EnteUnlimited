# Folders as Collections: Filing Large Document Archives in Ente Locker

*A proposal. December 2026.*

## Abstract

Many people file documents in folders: taxes, insurance, contracts, one folder per year. Ente Locker offers a flat list of collections instead. We propose to keep that structure and to treat every folder name as a **collection**. A document belongs to the collections of its whole folder path, so it can appear in several hierarchies without being copied. On a PC the archive can then look like an ordinary folder tree. The main obstacle is number: such an archive quickly has hundreds of collections. We suggest a collection search, level-by-level selection that builds on Locker's existing filter, and the option for a partner to add documents to shared collections. The smallest step, a search field in the collection filter, is useful on its own.

Statements about how Locker behaves today come from reading its source code and documentation. Nothing proposed here has been built or tested.

## 1. Problem

A typical household archive is a tree:

```
Tax
└── 2026
    ├── Letters from the tax office
    ├── Receipts
    └── To be submitted later
```

Folders are familiar from Linux and Windows, but they force one place per document. A tradesman's invoice belongs under `House` and under `Tax`, and ends up copied or hard to find.

Collections solve this, and we consider them the better filing system. Locker already has this: collections are flat, and a document can be in several. What is missing is a way to work with **many** of them, and a way to see them as a tree where that is wanted.

## 2. Requirements

1. **Collections stay the basis.** Locker's basic structure does not change.
2. **A folder tree on the desktop.** On Linux and Windows the archive can look like normal folders, and documents and folders can be moved there. No native app for these systems is required.
3. **One document, several places,** without duplicates.
4. **Usable with hundreds of collections** (at least 100, probably several hundred), on the phone as well.
5. **Sharing follows the tree.** Sharing a folder covers its substructure, and what is moved into it becomes shared.
6. **Filing together.** The people shared with can view, and can add their own documents to shared collections. They cannot change the owner's documents or structure.
7. **No tight limit on the number of files.** Archives grow every year and documents often have to be kept for a long time.

## 3. Folders as collections

Every folder name becomes a collection. A document is in all collections on its path: a receipt in `Tax / 2026 / Receipts` is in `Tax`, `2026` and `Receipts`. A collection stands on its own and may be used in several hierarchies.

**What collections alone cannot do** is rebuild the tree. A document filed in `Car / 2025` and `House / 2026` is in `Car, 2025, House, 2026`. Nothing says which year belongs where, so it would also show up in `Car / 2026`. The order of `{A, B}` is unknown as well.

**Proposal:** store the full paths with each document, in its encrypted metadata. The paths are the source of truth for the desktop tree, and the collections are derived from them. Locker's apps keep working with collections only. Moving a folder then means rewriting paths and updating the collections of the documents below it, which the desktop client does. Empty folders have to be recorded separately. It still needs checking whether current apps preserve an extra metadata field when a document is edited.

*Alternative considered:* one collection per folder node with a reference to its parent. It rebuilds the tree directly and makes moving cheap, but `Insurance` under `Car` and under `House` become two different collections, which gives up the free use of collections.

## 4. Hierarchy and selection

### 4.1 Where Locker lists all collections today

| | Mobile | Web |
| --- | --- | --- |
| Filter chips above the documents | one per collection | one per collection |
| Filter menu | sheet with all chips | dropdown with all collections |
| "All collections" | one list | one grid |
| Choosing collections for a document | all chips, no search | a row with all chips |

This works for twenty collections, not for several hundred.

### 4.2 Principle: never show all collections at once

- A short chip row: selected collections first, then collections still present in the result, limited to about ten (pinned, recently used, most documents), then "more". Collections already have an `order` field, which Locker's sorting does not use.
- A document count per collection.
- One searchable collection picker everywhere (see 5).

### 4.3 Clicking through levels

Both apps already let you select several collections, show only documents that are in all of them, and then reorder or narrow the other chips. Because a document is also in the collections of its parent folders, this **is** a drill-down: after `Tax`, only collections found on tax documents remain.

To make it feel like a tree, each collection gets a **level**. The selection starts with level 1. After a tap, the collections of the next level found on the remaining documents come first, and everything else is under "more".

A collection can occur at different depths: `2026` may be a top folder in one place and a sub-folder of `Tax` in another. If it only had its highest level, it would be missing from the second step under `Tax`. We therefore suggest storing **all** levels of a collection. Using only the highest level is simpler and also possible.

Levels can be computed from the paths. Collections created by hand count as level 1. Current apps ignore levels, so this ordering needs app changes, while the narrowing itself works today.

## 5. Search

The goal: type in the filter, pick the matching collections, and see the documents that carry them.

- The global search already matches collection names as well as documents, with a switch between "items" and "collections". Matching collections are listed as entries; they do not act as filters.
- The filter already combines several collections but has **no text field**.
- Search and collection filter cannot be combined: while searching, the filtered view is replaced.

**Proposal:** a search field at the top of the filter sheet (mobile) and filter menu (web) that narrows the offered collections, with selected ones staying visible. The same picker serves adding a document and "all collections". This appears to be a small change in the apps only: selections are kept as collection IDs, independent of which chips are shown, and name matching exists. It needs no server change, no levels and no paths. Searching text within the filtered documents could follow.

## 6. Sharing

### 6.1 Today

- Only whole collections can be shared with other users. Single items can be shared by public link.
- Locker shares **view-only**. This part works well for us.
- The server also has a `COLLABORATOR` role that may add its **own** files to a shared collection. Locker does not offer it. The mobile upload and edit pickers already list every collection the user may add to; the web create dialog lists only the user's own.
- Each collection has its own key; nothing is inherited between collections.
- A bulk sharing endpoint exists (up to 100 collections per call). Ente Photos uses it, Locker does not.
- Recipients receive a collection's public metadata, not the owner's private metadata.

### 6.2 With folders as collections

- Sharing a folder means sharing its collections. The client has to keep this up to date on every create and move. To click through levels, recipients need the sub-collections too, and the level information must be in public metadata.
- Filing together needs the collaborator role in Locker.
- **Limit of reused collections:** sharing a collection shares all its documents. Sharing `2026` for the tax folder also shares everything else from 2026. Options: more specific names (`Tax 2026`), separate collections for shared trees, or an additional collection per shared folder.
- The server lets a user add only files they own to a collection. The owner of a tree therefore cannot put a partner's document into further collections, and a recipient cannot put a received document into their own collections.
- A partner using an unchanged app sets collections but no paths. The desktop client would have to place such documents from their collections or show them as unsorted.

## 7. Example: the yearly tax file

Two partners collect what they need for the tax return.

1. One of them has the folders `Tax / 2026 /` with `Letters from the tax office`, `Receipts` and `To be submitted later`.
2. A letter from the tax office is scanned with the phone and added to `Tax`, `2026`, `Letters from the tax office`.
3. A tradesman's invoice goes into `House` and also `Tax`, `2026`, `Receipts`. It exists once and appears in both places.
4. The tax collections are shared. The other partner adds their own donation receipt to `Tax` and `2026`, without being able to change anything else.
5. In spring, tapping `Tax`, `2026`, `To be submitted later` shows exactly what is still missing at the tax office.
6. On the PC the same archive is a folder tree. Dragging a document from `To be submitted later` to `Receipts` changes its path and its collections.

The next year adds another set of documents, and the old ones stay. This is why a fixed file limit works against the use: the mobile app currently stops at 1000 files per account for paid plans (the value is built into the app; the web app follows the server).

## 8. Open questions

1. How should a folder with reused collections be shared without exposing more than intended?
2. How many documents and collections can the apps sync comfortably? The mobile app requests each changed collection separately and in parallel, the web app one after the other, so a first sign-in with 1000 collections means about 1000 requests. This should be measured.
3. Do current apps preserve additional document metadata when editing?
4. Should recipients be able to put received documents into their own collections?
5. All levels per collection, or only the highest?

## 9. Proposal to the Ente team

We suggest four independent steps, smallest first.

1. **Search field in the collection filter and picker** (mobile and web).
2. **Keep long collection lists manageable:** a capped chip row, pinned and recent collections first, document counts.
3. **Offer the collaborator role in Locker,** including shared collections in the web create dialog.
4. **Hierarchy:** paths and levels in encrypted metadata, level-by-level selection, and a tree view with moving in the web app.

Related request: let the mobile app follow the server's file limit, and consider a higher limit for document archives.

We would be glad to hear whether these directions fit your plans for Locker, and which of them you would accept as contributions.

## Appendix: where to look in the code

| Topic | Files |
| --- | --- |
| Multi-collection filter | mobile `apps/locker/lib/ui/components/recents_section_widget.dart`; web `apps/locker/src/components/items/ItemList.tsx`, `collections/CollectionFilters.tsx` |
| Search | mobile `ui/mixins/search_mixin.dart`, `ui/components/search_result_view.dart` |
| Collection picker | mobile `ui/components/collection_selection_widget.dart` |
| Sharing | web `apps/locker/src/services/collection-sharing.ts`; mobile `ui/sharing/`; server `ente/access.go`, `pkg/controller/collections/file_action.go`, `share.go` |
| Sync | mobile `services/collections/collections_service.dart`; web `services/sync/sync.ts` |
