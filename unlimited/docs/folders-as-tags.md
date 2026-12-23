# Folders as collections: a folder tree for Ente Locker

Status: draft, brainstorming in progress (last update 2026-12-23).

## 1. Problem

We would like to organise documents in Ente Locker the way we do on a Linux or Windows PC: a nested folder tree. Locker has a flat list of collections.

## 2. Requirements

1. **Tree view on the desktop.** On Linux and Windows the archive should be able to look like a normal folder tree. There is no native Locker app for these systems, which is acceptable.
2. **Every folder maps to a tag**, that is, to a Locker collection.
3. **One document, several places.** A document can appear in two different hierarchies without being duplicated.
4. **Usable on the phone** with hundreds or even a thousand collections.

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

## 6. Proposed direction (first draft)

1. **One collection per folder**, with an optional `parentID` in the collection's encrypted metadata. No server change should be needed (assumption, not yet verified). Older clients would keep showing a flat list.
2. **Store only the folder a document is filed in**, and compute the levels above on the client. (Open, see 4.2 and question 3.)
3. **Smarter collection selection**, useful even without any hierarchy:
   - a search field in the picker and in "all collections",
   - show and search the full path (`Car / Insurance`),
   - recently used and pinned collections first,
   - a collapsible tree picker,
   - filters that only offer collections which still lead to a result.
4. **Tree view in the web app** for the desktop.

A small first step for upstream could be item 3 alone: it helps everyone with many collections and does not depend on the hierarchy decision.

## 7. Open questions

1. Should equally named folders in different places be the same tag or different folders?
2. On the desktop, is viewing the tree enough, or should documents and folders also be moved there?
3. Must older or unchanged apps find everything below a top-level folder, and must sharing a folder include its subfolders?
4. How many folders and documents do we realistically expect?
5. Would the Ente team accept a parent reference in collection metadata, and how would it interact with sharing?
