# Folders as collections: a folder tree for Ente Locker

Status: draft, brainstorming in progress (last update 2026-12-23).

## 1. Problem

We would like to organise documents in Ente Locker the way we do on a Linux or Windows PC: a nested folder tree. Locker has a flat list of collections.

## 2. Requirements

1. **Folder tree on the desktop.** On Linux and Windows the archive should be able to look like a normal folder tree, and **documents and folders can be moved there**. There is no native Locker app for these systems, which is acceptable.
2. **Every folder maps to a tag**, that is, to a Locker collection.
3. **One document, several places.** A document can appear in two different hierarchies without being duplicated.
4. **Usable on the phone** with hundreds or even a thousand collections.
5. **Sharing follows the tree.** Sharing a folder shares its whole substructure. Whatever is moved into a shared folder becomes shared.

## Example: the yearly tax file

A use everyone knows, and the one we have in mind:

```
Tax
└── 2026
    ├── Letters from the tax office
    ├── Receipts
    └── To be submitted later
```

As tags, a receipt from 2026 simply carries `Tax`, `2026` and `Receipts`. In the filter, tapping `Tax`, then `2026`, then `To be submitted later` leaves exactly the documents still to be sent in. A document that also belongs elsewhere (say a tradesman's invoice under `House`) gets one more tag instead of a copy.

**Filing together.** One partner keeps the tax tags and shares them. The other sees them as today, and can also **add** their own documents to `Tax` and `2026`, without being able to change the owner's documents or structure.

What this needs:

- Seen in the code: the server has a `COLLABORATOR` role that may add one's own files to a shared collection. The mobile upload and edit pickers already offer every collection the user may add to.
- Missing: Locker always shares as `VIEWER`, so there is no way to grant this role, and the web app's create dialog only offers one's own collections. Not tried out.
- To watch: a tag like `2026` is likely used elsewhere too. Sharing it shares all of those documents (see 6.2).

**Why we do not want a file limit.** Tax documents pile up every year and have to be kept. An archive like this is a very good use of Locker, and a fixed number of files (currently 1000 in the mobile app) works against it.

## 3. Initial idea

Every folder becomes a tag. A document gets the tags of all folders on its path up to the root, so a document on level 5 has 5 tags. This is very flexible: several places simply means several sets of tags.

## 4. Critique

### 4.1 Plain name tags cannot be turned back into a tree

If a tag is identified by its name only:

- `/Car/Insurance` and `/House/Insurance` share the tag `Insurance`.
- A document filed in `/Car/2025` and `/House/2026` carries `Car, 2025, House, 2026`. Nothing says which year belongs to which branch, so it also shows up in `/Car/2026`.
- The order is lost: `{A, B}` can mean `/A/B` or `/B/A`.

So name tags alone do not meet requirement 1. One way out is a separate collection per folder node. We prefer to keep a tag standing on its own and to store the tree elsewhere, see 8.

### 4.2 Should ancestor tags be stored on the document?

| | Store all ancestors | Store only the folder itself |
| --- | --- | --- |
| Filtering by a top-level folder in today's apps | works | only direct documents |
| Sharing a top-level folder | includes everything below (as a flat list) | direct documents only |
| Moving a folder with its subtree | every document below must be re-tagged | one change to the parent reference |
| Consistency | can drift if a client only adds the leaf | nothing to keep in sync |

A client that understands parent references can compute "everything below `Car`" itself, so storing ancestors mainly helps clients that do **not** understand the tree.

### 4.3 Scale

Looking at the current code:

- The mobile app requests the files of each changed collection separately, all in parallel (`mobile/apps/locker/lib/services/collections/collections_service.dart`, `sync()`). The web app does it one after the other (`web/apps/locker/src/services/sync/sync.ts`). With 1000 folders, a first sign-in means about 1000 requests. This needs to be measured.
- The collection picker on mobile lays out every collection as a chip in one wrapping list, without a search field (`ui/components/collection_selection_widget.dart`).
- The "all collections" list is one flat, alphabetical list (favorites first).

## 5. What already exists

- Both apps let you select several collections and show only documents that are in **all** of them (mobile: `ui/components/recents_section_widget.dart`; web: `components/items/ItemList.tsx`). Both also reorder or narrow the other chips accordingly. This is already most of a tag filter.
- Search matches collection names (`ui/mixins/search_mixin.dart`).
- A document can be in several collections.

## 6. Sharing

### 6.1 How it works today

Seen in the code and in `docs/docs/locker/`:

- Only **whole collections** can be shared with other Ente users. A single item needs a collection of its own, or a public link.
- Locker shares **view-only**: web sends the role `VIEWER` (`web/apps/locker/src/services/collection-sharing.ts`), mobile fixes it to viewer and the participant menu only offers "Remove access" (`ui/sharing/add_email_bottom_sheet.dart`, `share_collection_bottom_sheet.dart`).
- The server also knows `COLLABORATOR` and `ADMIN`, which may add files (`server/ente/access.go`). Adding only works with one's own files, and `move-files` requires owning both collections and the files (`server/pkg/controller/collections/file_action.go`).
- Each collection has its own key, which is encrypted for every recipient. There is no inheritance between collections.
- The server has a bulk endpoint, `/collections/share/bulk`, for up to 100 collections per call. Ente Photos uses it, Locker does not.
- People a collection is shared with receive its public metadata, but not the owner's private collection metadata (`GetCollectionsSharedWithUser` in `server/pkg/repo/collection.go`).
- Public links exist per item and per collection.

### 6.2 What this means for a shared folder tree

(Design conclusions, not tested.)

- Recipients only see documents in collections shared with them. Sharing a folder therefore means sharing collections, and the **client** has to keep that up to date on every create and move.
- Since a tag stands on its own and is reused (see 7.3), sharing a tag shares **all** its documents, also those from other hierarchies. Sharing `Car` including `Insurance` would expose house insurance too. This is not solved yet.
- Anything recipients need to rebuild the tree (paths, levels) must be in public metadata, not in the owner's private metadata.
- Recipients can look today. **Adding** their own documents to a shared tag is supported by the server (`COLLABORATOR`), but Locker does not offer it. Changing or moving the owner's documents is not wanted.

## 7. Handling hundreds or thousands of tags

Guiding decision: Locker's basic structure stays as it is. We consider tagging the better filing system, so we only change how tags are **found and offered**.

### 7.1 Where all tags are listed today

| | Mobile | Web |
| --- | --- | --- |
| Filter chips above the documents | one chip per collection | one chip per collection |
| Filter menu | sheet with all chips | dropdown with all collections |
| "All collections" | one list | one grid |
| Choosing collections for a document | all chips, no search | a row with all chips |

The global search does match collection names, but these four places have no search of their own.

### 7.2 Principle: never show all tags at once

1. **One searchable tag picker**, used for filtering, adding and "all collections". Typing `ins` finds `Insurance`.
2. **A short chip row:** selected tags first, then the tags that still occur in the result, limited to about ten (pinned, recently used, most documents), then "more". The collection model already has an `order` field, which Locker's sorting does not use.
3. **Drill-down with the existing filter.** Both apps already narrow the chips to tags that occur on the remaining documents. If a document also carries its ancestor tags, selecting `Car` offers `Insurance`, `2025` and so on, with no new logic.
4. **Top level first.** The unfiltered chip row shows level 1 tags (see 7.3).
5. A document count per tag.

This changes the recommendation in 4.2: **store the ancestor tags**, as in the initial idea. Drill-down then works with the existing filter, even in unchanged apps. The price is that moving a subtree re-tags every document below it, which the desktop client has to do.

Still to measure: sync time with 1000 collections (see 4.3). No UI change helps there.

### 7.3 Tag levels

Proposal: a tag stands on its own and may occur in several hierarchies. Each tag gets a **level**: the highest place (closest to the root) where it occurs. Selection starts with level 1. After tapping a tag, the level 2 tags found on the remaining documents are offered first, and everything else is under "more".

In favour:

- Clicking through feels like a folder tree, while Locker stays a tag system.
- One number per tag, no parent references needed for selection.
- One tag (`Insurance`) serves all hierarchies.

Against:

- **A tag used at different depths only has one level.** If `2025` is a top folder once and a sub-folder of `Car` elsewhere, it becomes level 1, appears among the top tags and is missing from the second step under `Car` (it is under "more"). Alternative: store **all** levels of a tag (`2025`: 1 and 2) and offer it at each.
- A level says nothing about which parent. That is fine for filtering, because only tags found on the remaining documents are offered, but it cannot rebuild the desktop tree (4.1).
- Unchanged apps ignore levels, so the two-step selection needs app changes. The plain narrowing filter works today.
- Levels change when folders move and must be updated by the client.
- Tags created by hand in the app have no level; treat them as level 1.

### 7.4 Search

Goal: in the filter, type to find tags, select them, and see the documents carrying them.

Seen in the code:

- The global search matches collection names (substring) as well as documents, with a switch between "items" and "collections" (mobile `ui/mixins/search_mixin.dart`, `ui/components/search_result_view.dart`; web `components/items/ItemList.tsx`). Matching collections are listed as entries of their own; they do not act as filters.
- The filter has all the logic needed (several tags, documents must carry all of them), but **no text field**: mobile shows every chip in a small scrolling sheet (`_FilterBottomSheet` in `recents_section_widget.dart`), web a menu of all collections (`CollectionFilters.tsx`).
- Search and tag filter cannot be combined: while searching, the filtered home view is replaced.

Proposal: a search field at the top of the filter sheet or menu that narrows the offered tags. Selected tags stay visible while typing.

Assessment (not built or tested): this is a small, purely client-side change in both apps. Selections are stored as collection IDs, independent of which chips are shown, and name matching already exists. No server or data model change, and it needs neither levels nor paths. Searching text **within** the filtered documents would be a further step.

## 8. Proposed direction (draft)

1. **One tag (collection) per folder name**, usable in several hierarchies.
2. **A document carries all tags of its path** (see 7.2).
3. **Store the full paths with each document** (encrypted file metadata), for example `Car/Insurance/2025`. The paths are the source of truth for the desktop tree, the tags are derived from them, and levels can be computed from them. Without this, the tree is ambiguous (4.1). Not yet checked: whether existing apps keep such an extra field when a document is edited. Empty folders would need to be stored separately.
4. **Sharing a folder shares all tags below it**, maintained by the client. **Caution:** because tags are reused, sharing `Car` must not share the whole `Insurance` tag, which also holds house documents. See open question 1.
5. **Smarter tag selection** as in 7.2 and 7.3.
6. **Tree view with moving in the web app** for the desktop.

**First step for upstream:** the search field in the tag filter (7.4). It helps everyone with many collections and does not depend on any other decision here.

## 9. Open questions

1. How can sharing a folder work with reused tags? Sharing a tag shares all its documents. Options: separate tags for shared trees, or an extra collection per shared folder.
2. Can recipients also put documents they **received** under their own tags? The server only lets users add files they own, so probably not directly. To be tried out.
3. Would the Ente team accept the extra metadata (paths, levels)?

Decided so far: documents and folders can be moved on the desktop, sharing includes the substructure, Locker's basic structure stays unchanged, a tag stands on its own and may occur in several hierarchies. Recipients view as today and may add their own documents to shared tags. Expected size: at least 100 tags, probably several hundred.
