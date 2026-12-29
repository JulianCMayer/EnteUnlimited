/**
 * The folder model: every folder is a collection named after its whole path
 * ("Tax / 2026"), and a document in a folder is also a member of the folders
 * above it. All rules about that live here.
 */

export type FolderPath = string[];

const separator = " / ";

export const folderPathOfName = (name: string): FolderPath =>
    name
        .split(/\s+\/\s+/)
        .map((part) => part.trim())
        .filter((part) => part !== "");

export const folderNameOfPath = (path: FolderPath) => path.join(separator);

export const samePath = (a: FolderPath, b: FolderPath) =>
    a.length === b.length && a.every((part, i) => part === b[i]);

export const isWithin = (path: FolderPath, folder: FolderPath) =>
    path.length >= folder.length &&
    samePath(path.slice(0, folder.length), folder);

/** Why a single folder name typed by a user cannot be used, if so. */
export const folderNameProblem = (name: string) => {
    if (name.trim() === "") return "empty";
    return name.includes("/") ? "slash" : undefined;
};

export interface Folder {
    path: FolderPath;
    /** The own collections of exactly this path; empty if only implied. */
    collectionIDs: number[];
}

export interface FolderCollection {
    id: number;
    name: string;
}

/** All folders, including those only implied by a deeper one, sorted. */
export const buildFolders = (collections: FolderCollection[]): Folder[] => {
    const folders = new Map<string, Folder>();
    for (const { id, name } of [...collections].sort((a, b) => a.id - b.id)) {
        const path = folderPathOfName(name);
        for (let depth = 1; depth <= path.length; depth++) {
            const prefix = path.slice(0, depth);
            const key = JSON.stringify(prefix);
            const folder = folders.get(key) ?? {
                path: prefix,
                collectionIDs: [],
            };
            if (depth === path.length) folder.collectionIDs.push(id);
            folders.set(key, folder);
        }
    }
    return [...folders.values()].sort((a, b) => comparePaths(a.path, b.path));
};

const comparePaths = (a: FolderPath, b: FolderPath) => {
    for (let i = 0; i < Math.min(a.length, b.length); i++) {
        const order = a[i]!.localeCompare(b[i]!, undefined, { numeric: true });
        if (order !== 0) return order;
    }
    return a.length - b.length;
};

export const subfoldersOf = (folders: Folder[], parent: FolderPath) =>
    folders.filter(
        ({ path }) =>
            path.length === parent.length + 1 && isWithin(path, parent),
    );

/** Drop the paths that are merely above another one in the list. */
const leaves = (paths: FolderPath[]) =>
    paths.filter(
        (path, i) =>
            !paths.some(
                (other, j) =>
                    i !== j &&
                    isWithin(other, path) &&
                    (other.length > path.length || j < i),
            ),
    );

/** The folders a document is shown in. */
export const foldersOfDocument = (
    folders: Folder[],
    collectionIDs: number[],
): FolderPath[] => {
    const ids = new Set(collectionIDs);
    return leaves(
        folders
            .filter((folder) => folder.collectionIDs.some((id) => ids.has(id)))
            .map((folder) => folder.path),
    );
};

/** Move a document out of `from` (and what is below it) into `to`. */
export const moveDocument = (
    current: FolderPath[],
    from: FolderPath,
    to: FolderPath,
) =>
    leaves([
        ...(from.length === 0
            ? []
            : current.filter((path) => !isWithin(path, from))),
        ...(to.length === 0 ? [] : [to]),
    ]);

/** Show a document in `to` as well. */
export const addDocument = (current: FolderPath[], to: FolderPath) =>
    leaves(to.length === 0 ? current : [...current, to]);

/** Rewrite paths after the folder `from` became `to`. */
export const renamePaths = (
    paths: FolderPath[],
    from: FolderPath,
    to: FolderPath,
) =>
    paths.map((path) =>
        isWithin(path, from) ? [...to, ...path.slice(from.length)] : path,
    );

/** Every folder a document must be a member of to sit in `paths`. */
export const membershipPaths = (paths: FolderPath[]): FolderPath[] => {
    const all = new Map<string, FolderPath>();
    for (const path of paths) {
        for (let depth = 1; depth <= path.length; depth++) {
            const prefix = path.slice(0, depth);
            all.set(JSON.stringify(prefix), prefix);
        }
    }
    return [...all.values()];
};
