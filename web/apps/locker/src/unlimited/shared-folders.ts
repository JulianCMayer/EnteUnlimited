import {
    isImportantCollection,
    isUncategorizedCollection,
    type LockerCollection,
} from "@/types";
import {
    buildFolders,
    folderNameOfPath,
    folderPathOfName,
    type Folder,
    type FolderPath,
} from "./folder-paths";

/**
 * First segment of the paths below "Shared with me". A control character keeps
 * it apart from every name a person can type.
 */
export const sharedRoot = "\u0001shared";

export const isSharedPath = (path: FolderPath) => path[0] === sharedRoot;

/**
 * What others share with this person, as read only folders:
 * "Shared with me" / owner / the folder names of the owner.
 */
export const sharedFolders = (
    collections: LockerCollection[],
    currentUserID: number | undefined,
): Folder[] =>
    buildFolders(
        collections
            .filter(
                (c) =>
                    currentUserID !== undefined &&
                    c.owner.id !== currentUserID &&
                    !isImportantCollection(c) &&
                    !isUncategorizedCollection(c),
            )
            .map((c) => ({
                id: c.id,
                name: folderNameOfPath([
                    sharedRoot,
                    c.owner.email?.replaceAll("/", " ") || `${c.owner.id}`,
                    ...folderPathOfName(c.name),
                ]),
            })),
    );
