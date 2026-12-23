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

## 3. Initial idea

Every folder becomes a tag. A document gets the tags of all folders on its path up to the root, so a document on level 5 has 5 tags. This is very flexible: several places simply means several sets of tags.

## 4. Critique

### 4.1 Plain name tags cannot be turned back into a tree

If a tag is identified by its name only:

- `/Car/Insurance` and `/House/Insurance` share the tag `Insurance`.
- A document filed in `/Car/2025` and `/House/2026` carries `Car, 2025, House, 2026`. Nothing says which year belongs to which branch, so it also shows up in `/Car/2026`.
- The order is lost: `{A, B}` can mean `/A/B` or `/B/A`.

So requirement 1 is not met. **Each folder needs its own identity**: one collection per folder node, plus a reference to its parent. Two folders may then have the same name and still be different.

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

- To keep the substructure visible, **every folder collection in the subtree has to be shared** with the same people. Storing ancestor tags is then not needed for sharing. Sharing only the top folder, with ancestor tags on the documents, would give the recipient one flat list.
- The **client** has to keep this up to date: a new or moved-in folder gets shared, a moved-out folder gets unshared. A client that does not know the tree will not do this.
- A document moved into a shared folder is shared because it now belongs to a shared collection. Moving it out ends the access, unless it is still in another shared folder.
- The parent reference must be in the **public** collection metadata, otherwise recipients cannot rebuild the tree. A parent the recipient has no access to is treated as the root.
- Recipients can look, but not add or move. Changing that would need more than switching the role: moving other people's files is not possible today.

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

1. **One searchable tag picker**, used for filtering, adding and "all collections". Typing `ins 25` finds `Car / Insurance / 2025`.
2. **A short chip row:** selected tags first, then the tags that still occur in the result, limited to about ten (pinned, recently used, most documents), then "more". The collection model already has an `order` field, which Locker's sorting does not use.
3. **Drill-down with the existing filter.** Both apps already narrow the chips to tags that occur on the remaining documents. If a document also carries its ancestor tags, selecting `Car` offers `Insurance`, `2025` and so on, with no new logic.
4. **Top level first.** With the optional parent reference, the unfiltered chip row can show only root tags.
5. **Path as the label** where names repeat (`Insurance · Car`), and a document count per tag.

This changes the recommendation in 4.2: **store the ancestor tags**, as in the initial idea. Drill-down then works with the existing filter, even in unchanged apps. The price is that moving a subtree re-tags every document below it, which the desktop client has to do.

Still to measure: sync time with 1000 collections (see 4.3). No UI change helps there.

## 8. Proposed direction (draft)

1. **One collection per folder**, with an optional `parentID` in the collection's public (encrypted) metadata. We assume this needs no server change. Older clients keep showing a flat list.
2. **A document carries the tags of its folder and all folders above** (see 7.2).
3. **Sharing a folder shares all its sub-folders** (bulk endpoint), and the client maintains this on every create and move.
4. **Smarter tag selection** as in 7.2, useful even without any hierarchy.
5. **Tree view with moving in the web app** for the desktop.

A small first step for upstream could be item 4 alone: it helps everyone with many collections and does not depend on the hierarchy decision.

## 9. Open questions

1. Should people a folder is shared with only view it, or also add documents? (Left open.)
2. Can recipients put shared documents under their own tags? The server only lets users add files they own to a collection, so probably not directly. To be tried out.
3. How many tags and documents do we realistically expect?
4. Would the Ente team accept a parent reference in collection metadata?

Decided so far: equally named folders must stay distinct (one collection per folder node), documents and folders can be moved on the desktop, sharing includes the substructure, and Locker's basic structure stays unchanged.
