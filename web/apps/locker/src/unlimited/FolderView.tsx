import { downloadLockerFile } from "@/services/download";
import {
    getItemTitle,
    hasDownloadableObject,
    isLockerItemOwner,
    type LockerCollection,
    type LockerItem,
    type LockerUploadCandidate,
} from "@/types";
import CloseRoundedIcon from "@mui/icons-material/CloseRounded";
import CreateNewFolderOutlinedIcon from "@mui/icons-material/CreateNewFolderOutlined";
import DeleteOutlineRoundedIcon from "@mui/icons-material/DeleteOutlineRounded";
import DriveFileMoveOutlinedIcon from "@mui/icons-material/DriveFileMoveOutlined";
import DriveFileRenameOutlineIcon from "@mui/icons-material/DriveFileRenameOutline";
import FileDownloadOutlinedIcon from "@mui/icons-material/FileDownloadOutlined";
import FileOpenOutlinedIcon from "@mui/icons-material/FileOpenOutlined";
import FileUploadOutlinedIcon from "@mui/icons-material/FileUploadOutlined";
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import GridViewRoundedIcon from "@mui/icons-material/GridViewRounded";
import InfoOutlinedIcon from "@mui/icons-material/InfoOutlined";
import KeyboardCommandKeyRoundedIcon from "@mui/icons-material/KeyboardCommandKeyRounded";
import PersonAddAlt1OutlinedIcon from "@mui/icons-material/PersonAddAlt1Outlined";
import SearchRoundedIcon from "@mui/icons-material/SearchRounded";
import SwapVertRoundedIcon from "@mui/icons-material/SwapVertRounded";
import ViewListRoundedIcon from "@mui/icons-material/ViewListRounded";
import VisibilityOutlinedIcon from "@mui/icons-material/VisibilityOutlined";
import {
    Box,
    Breadcrumbs,
    Button,
    Dialog,
    DialogActions,
    DialogContent,
    DialogTitle,
    IconButton,
    InputAdornment,
    LinearProgress,
    Link,
    ListItemIcon,
    ListItemText,
    Menu,
    MenuItem,
    Paper,
    Snackbar,
    TextField,
    Typography,
    useMediaQuery,
} from "@mui/material";
import log from "ente-base/log";
import { t } from "i18next";
import React, { useEffect, useMemo, useRef, useState } from "react";
import { CommandPalette, type Command } from "./CommandPalette";
import { DetailPane, type DetailAction } from "./DetailPane";
import { canPreview } from "./file-preview";
import {
    applyUndo,
    completeFolders,
    createFolder,
    folderCollections,
    moveDocuments,
    relocateFolder,
    removeFolder,
    undoFor,
    type FolderContext,
    type Undo,
} from "./folder-actions";
import {
    buildFolders,
    folderNameProblem,
    foldersOfDocument,
    isWithin,
    samePath,
    subfoldersOf,
    type Folder,
    type FolderPath,
} from "./folder-paths";
import {
    itemSize,
    matchesQuery,
    sortDocuments,
    sortFolders,
    sortKeys,
    type SortKey,
} from "./folder-sort";
import { EntryIcon, FolderEntry } from "./FolderEntry";
import { FolderPicker } from "./FolderPicker";
import { migrateLegacyFolders, needsMigration } from "./legacy-folders";
import { PreviewContent } from "./PreviewContent";
import { isSharedPath, sharedFolders, sharedRoot } from "./shared-folders";
import { useRowGestures } from "./use-row-gestures";
import { useViewSettings } from "./use-view-settings";

type Row =
    | { key: string; folder: Folder; item?: undefined }
    | { key: string; item: LockerItem; folder?: undefined };

interface NameDialog {
    rename?: FolderPath;
    initial: string;
}

const sortLabel = (key: SortKey) =>
    ({
        name: t("folderSortName"),
        date: t("folderSortDate"),
        size: t("folderSortSize"),
        type: t("folderSortType"),
    })[key];

const segmentName = (segment: string) =>
    segment === sharedRoot ? t("folderSharedWithMe") : segment;

const pathName = (path: FolderPath) =>
    [t("folders"), ...path.map(segmentName)].join(" / ");

const sizeText = (bytes: number) => {
    const units = ["B", "KB", "MB", "GB"];
    const power = Math.min(
        Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(1024)),
        units.length - 1,
    );
    const value = bytes / 1024 ** power;
    return `${value.toFixed(power && value < 10 ? 1 : 0)} ${units[power]}`;
};

export const FolderView: React.FC<{
    items: LockerItem[];
    collections: LockerCollection[];
    currentUserID: number | undefined;
    onOpenItem: (itemID: number) => void;
    onEditItem?: (item: LockerItem) => void;
    onDeleteItems?: (items: LockerItem[]) => void;
    onShareCollection?: (collection: LockerCollection) => void;
    onChanged: () => void | Promise<void>;
    folder: FolderPath;
    onFolderChange: (folder: FolderPath) => void;
    /** Files from the computer were dropped onto this folder. */
    onDropFiles: (folder: FolderPath) => void;
    onUploadItems: (items: LockerUploadCandidate[]) => void;
}> = ({
    items,
    collections,
    currentUserID,
    onOpenItem,
    onEditItem,
    onDeleteItems,
    onShareCollection,
    onChanged,
    folder,
    onFolderChange,
    onDropFiles,
    onUploadItems,
}) => {
    const [undo, setUndo] = useState<Undo>();
    const [dropTarget, setDropTarget] = useState<string>();
    const [uploadAnchor, setUploadAnchor] = useState<HTMLElement>();
    const dragged = useRef<Row[]>([]);
    const filesInput = useRef<HTMLInputElement>(null);
    const folderInput = useRef<HTMLInputElement>(null);
    const [selected, setSelected] = useState<string[]>([]);
    const [anchor, setAnchor] = useState<string>();
    const [menu, setMenu] = useState<{
        keys: string[];
        position: { top: number; left: number };
    }>();
    const [moving, setMoving] = useState<Row[]>();
    const [naming, setNaming] = useState<NameDialog>();
    const [removing, setRemoving] = useState<Folder[]>();
    const [busy, setBusy] = useState<{ done: number; total: number }>();
    const [error, setError] = useState<string>();

    const [settings, setSettings] = useViewSettings();
    const { grid, details, sort } = settings;
    const [query, setQuery] = useState("");
    const [focused, setFocused] = useState<string>();
    const [sortAnchor, setSortAnchor] = useState<HTMLElement>();
    const [palette, setPalette] = useState(false);
    const [previewing, setPreviewing] = useState<LockerItem>();
    const searchInput = useRef<HTMLInputElement>(null);
    const listRef = useRef<HTMLDivElement>(null);
    const wide = useMediaQuery("(min-width: 1000px)");
    const phone = useMediaQuery("(max-width: 599px)");

    /** The own folders: everything that can be changed. */
    const folders = useMemo(
        () => buildFolders(folderCollections(collections, currentUserID)),
        [collections, currentUserID],
    );
    const allFolders = useMemo(
        () => [...folders, ...sharedFolders(collections, currentUserID)],
        [collections, currentUserID, folders],
    );
    const placed = useMemo(
        () =>
            items.map((item) => ({
                item,
                paths: foldersOfDocument(allFolders, item.collectionIDs),
            })),
        [allFolders, items],
    );
    const inShared = isSharedPath(folder);
    const searching = query.trim() !== "";
    const rows = useMemo<Row[]>(() => {
        const atTop = folder.length === 0;
        const inFolders = searching
            ? allFolders.filter(
                  ({ path }) =>
                      path.length > folder.length &&
                      isWithin(path, folder) &&
                      matchesQuery(segmentName(path.at(-1)!), query),
              )
            : subfoldersOf(allFolders, folder);
        const documents = placed
            .filter(({ item, paths }) => {
                if (searching) {
                    return (
                        matchesQuery(getItemTitle(item), query) &&
                        (atTop || paths.some((p) => isWithin(p, folder)))
                    );
                }
                if (!atTop) return paths.some((p) => samePath(p, folder));
                // Own documents that only others' folders hold stay visible.
                return isLockerItemOwner(item, currentUserID)
                    ? paths.every(isSharedPath)
                    : paths.length === 0;
            })
            .map(({ item }) => item);
        return [
            ...sortFolders(inFolders, sort).map((f) => ({
                key: `f:${JSON.stringify(f.path)}`,
                folder: f,
            })),
            ...sortDocuments(documents, sort).map((item) => ({
                key: `d:${item.id}`,
                item,
            })),
        ];
    }, [allFolders, currentUserID, folder, placed, query, searching, sort]);
    const selectedRows = rows.filter((row) => selected.includes(row.key));
    const selecting = selectedRows.length > 0;
    const gestures = useRowGestures(selecting);

    const open = (path: FolderPath) => {
        onFolderChange(path);
        setQuery("");
        setFocused(undefined);
        setSelected([]);
        setError(undefined);
    };

    const toggle = (key: string) => {
        setAnchor(key);
        setSelected((current) =>
            current.includes(key)
                ? current.filter((k) => k !== key)
                : [...current, key],
        );
    };
    const range = (key: string) => {
        const from = rows.findIndex((row) => row.key === (anchor ?? key));
        const to = rows.findIndex((row) => row.key === key);
        const keys = rows
            .slice(Math.min(from, to), Math.max(from, to) + 1)
            .map((row) => row.key);
        setSelected((current) => [...new Set([...current, ...keys])]);
    };

    const run = async (
        work: (context: FolderContext) => Promise<void>,
        { undoable = false } = {},
    ) => {
        if (currentUserID === undefined || busy) return;
        setBusy({ done: 0, total: 0 });
        setError(undefined);
        setUndo(undefined);
        const context: FolderContext = {
            collections: [...collections],
            currentUserID,
            documents: items.map((item) => ({ ...item })),
            onProgress: (done, total) => setBusy({ done, total }),
        };
        try {
            await work(context);
            setSelected([]);
            if (undoable) setUndo(undoFor(context, collections, items));
        } catch (e) {
            log.error("Folder change failed", e);
            setError(
                e instanceof Error && e.message === "folderExists"
                    ? t("folderExists")
                    : t("folderChangeFailed"),
            );
        } finally {
            await onChanged();
            setBusy(undefined);
        }
    };

    // Once per visit: take over folders of the first prototype.
    const migrated = useRef(false);
    useEffect(() => {
        if (migrated.current || !needsMigration(items, currentUserID)) return;
        migrated.current = true;
        void run(migrateLegacyFolders);
    });

    const move = (targets: Row[], to: FolderPath, keep: boolean) =>
        run(
            async (context) => {
                const documents = targets.flatMap((row) => row.item ?? []);
                if (documents.length > 0) {
                    await moveDocuments(context, documents, folder, to, keep);
                }
                for (const row of targets) {
                    if (!row.folder) continue;
                    const name = row.folder.path[row.folder.path.length - 1]!;
                    await relocateFolder(context, row.folder.path, [
                        ...to,
                        name,
                    ]);
                }
            },
            { undoable: true },
        );

    /** Sharing a folder covers everything below it. */
    const share = async (target: Folder, collection: LockerCollection) => {
        await run((context) =>
            completeFolders(
                context,
                context.documents.filter(
                    (item) =>
                        isLockerItemOwner(item, currentUserID) &&
                        foldersOfDocument(folders, item.collectionIDs).some(
                            (path) => isWithin(path, target.path),
                        ),
                ),
            ),
        );
        onShareCollection?.(collection);
    };

    // What shows up in the open folder while it is open, e.g. a new upload,
    // also belongs to the folders above.
    const known = useRef<Set<number>>(undefined);
    useEffect(() => {
        const arrived = known.current
            ? rows.flatMap((row) =>
                  row.item &&
                  !known.current!.has(row.item.id) &&
                  isLockerItemOwner(row.item, currentUserID)
                      ? [row.item.id]
                      : [],
              )
            : [];
        if (busy) return;
        known.current = new Set(items.map(({ id }) => id));
        if (arrived.length > 0 && folder.length > 1) {
            void run((context) =>
                completeFolders(
                    context,
                    context.documents.filter(({ id }) => arrived.includes(id)),
                ),
            );
        }
        // Only new data matters; the rest is read as of then.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [items, busy]);

    const pickedForUpload = (event: React.ChangeEvent<HTMLInputElement>) => {
        const files = Array.from(event.target.files ?? []);
        event.target.value = "";
        onUploadItems(
            files.map((file) => ({
                file,
                relativePath: file.webkitRelativePath || file.name,
                suggestedCollectionNames: [],
            })),
        );
    };

    const rowKeys = (targets: Row[]) => targets.map((row) => row.key);
    /** Handlers for a place that rows or files can be dropped on. */
    const dropOn = (key: string, path: FolderPath) =>
        isSharedPath(path) ? {} : dropHandlers(key, path);
    const dropHandlers = (key: string, path: FolderPath) => ({
        onDragOver: (event: React.DragEvent) => {
            const moving = dragged.current.length > 0;
            if (moving && rowKeys(dragged.current).includes(key)) return;
            if (moving) {
                event.preventDefault();
                event.dataTransfer.dropEffect = "move";
            } else if (!event.dataTransfer.types.includes("Files")) {
                return;
            }
            setDropTarget(key);
        },
        onDragLeave: (event: React.DragEvent) => {
            if (!event.currentTarget.contains(event.relatedTarget as Node)) {
                setDropTarget(undefined);
            }
        },
        onDrop: (event: React.DragEvent) => {
            setDropTarget(undefined);
            const targets = dragged.current;
            dragged.current = [];
            if (targets.length === 0) {
                // The page handles the files; it only needs the folder.
                onDropFiles(path);
                return;
            }
            event.preventDefault();
            if (!rowKeys(targets).includes(key) && !samePath(path, folder)) {
                void move(targets, path, false);
            }
        },
    });

    const download = (documents: LockerItem[]) =>
        run(async ({ onProgress }) => {
            for (const [index, item] of documents.entries()) {
                onProgress(index, documents.length);
                await downloadLockerFile(item.id, getItemTitle(item));
            }
        });

    const actionsFor = (targets: Row[]): DetailAction[] => {
        if (targets.length === 0) return [];
        const actions: DetailAction[] = [];
        const documents = targets.flatMap((row) => row.item ?? []);
        const targetFolders = targets.flatMap((row) => row.folder ?? []);
        const only = targets.length === 1 ? targets[0] : undefined;
        const allOwn = documents.every((item) =>
            isLockerItemOwner(item, currentUserID),
        );
        // Folders of others can be looked at, not changed.
        const readOnly =
            inShared || targetFolders.some((f) => isSharedPath(f.path));
        const downloadable = documents.filter(
            (item) => item.type === "file" && hasDownloadableObject(item),
        );

        if (only?.item && canPreview(only.item)) {
            const item = only.item;
            actions.push({
                label: t("folderPreview"),
                icon: <VisibilityOutlinedIcon />,
                run: () => setPreviewing(item),
            });
        }
        if (allOwn && !readOnly) {
            actions.push({
                label: t("folderMove"),
                icon: <DriveFileMoveOutlinedIcon />,
                run: () => setMoving(targets),
            });
        }
        if (downloadable.length > 0 && targetFolders.length === 0) {
            actions.push({
                label: t("download"),
                icon: <FileDownloadOutlinedIcon />,
                run: () => void download(downloadable),
            });
        }
        if (only?.folder && !readOnly) {
            const path = only.folder.path;
            actions.push({
                label: t("folderRename"),
                icon: <DriveFileRenameOutlineIcon />,
                run: () =>
                    setNaming({
                        rename: path,
                        initial: path[path.length - 1]!,
                    }),
            });
            const target = only.folder;
            const collection = collections.find(
                ({ id }) => id === only.folder.collectionIDs[0],
            );
            if (collection && onShareCollection) {
                actions.push({
                    label: t("share"),
                    icon: <PersonAddAlt1OutlinedIcon />,
                    run: () => void share(target, collection),
                });
            }
        }
        if (only?.item && onEditItem && allOwn) {
            const item = only.item;
            actions.push({
                label: t("edit"),
                icon: <DriveFileRenameOutlineIcon />,
                run: () => onEditItem(item),
            });
        }
        if (targetFolders.length === 0 && onDeleteItems && allOwn) {
            actions.push({
                label: t("delete"),
                icon: <DeleteOutlineRoundedIcon />,
                critical: true,
                run: () => onDeleteItems(documents),
            });
        } else if (documents.length === 0 && !readOnly) {
            actions.push({
                label: t("delete"),
                icon: <DeleteOutlineRoundedIcon />,
                critical: true,
                run: () => setRemoving(targetFolders),
            });
        }
        return actions;
    };

    const dialogOpen = !!(
        moving ||
        naming ||
        removing ||
        menu ||
        palette ||
        previewing ||
        sortAnchor ||
        uploadAnchor
    );
    const focusedRow = rows.find((row) => row.key === focused);
    /** What a key or the detail pane is about. */
    const current =
        selectedRows.length === 1
            ? selectedRows[0]
            : selecting
              ? undefined
              : focusedRow;

    /** Arrow keys walk through the rows, or the tiles of the grid. */
    const moveFocus = (key: string) => {
        const entries = Array.from(
            listRef.current?.querySelectorAll<HTMLElement>("[data-row]") ?? [],
        );
        if (entries.length === 0) return;
        const columns = entries.filter(
            (e) => e.offsetTop === entries[0]!.offsetTop,
        ).length;
        const at = entries.indexOf(document.activeElement as HTMLElement);
        const step = {
            ArrowUp: -columns,
            ArrowDown: columns,
            ArrowLeft: -1,
            ArrowRight: 1,
        }[key]!;
        const next =
            at < 0 ? 0 : Math.max(0, Math.min(entries.length - 1, at + step));
        entries[next]!.focus();
    };

    useEffect(() => {
        const onKeyDown = (event: KeyboardEvent) => {
            const target = event.target as HTMLElement;
            const command = event.ctrlKey || event.metaKey;
            // Not while a dialog or drawer of the app is in front.
            if (
                dialogOpen ||
                target.closest("input, textarea, [role=dialog], .MuiModal-root")
            ) {
                return;
            }
            const targets = selecting
                ? selectedRows
                : focusedRow
                  ? [focusedRow]
                  : [];
            const actions = actionsFor(targets);
            if (command && event.key.toLowerCase() === "k") {
                event.preventDefault();
                setPalette(true);
            } else if (command && event.key === "a") {
                event.preventDefault();
                setSelected(rows.map((row) => row.key));
            } else if (command || event.altKey) {
                if (event.altKey && event.key === "ArrowUp") {
                    event.preventDefault();
                    open(folder.slice(0, -1));
                }
            } else if (event.key === "Escape") {
                setSelected([]);
                setQuery("");
            } else if (event.key.startsWith("Arrow")) {
                event.preventDefault();
                moveFocus(event.key);
            } else if (event.key === "Backspace" && folder.length > 0) {
                event.preventDefault();
                open(folder.slice(0, -1));
            } else if (event.key === "/") {
                event.preventDefault();
                searchInput.current?.focus();
            } else if (event.key === "Delete") {
                actions.find((a) => a.critical)?.run();
            } else if (event.key === "F2") {
                actions.find((a) => a.label === t("folderRename"))?.run();
            } else if (event.key === "i" && wide) {
                setSettings({ details: !details });
            }
        };
        window.addEventListener("keydown", onKeyDown);
        return () => window.removeEventListener("keydown", onKeyDown);
    });

    // Touch screens use long press to select, so only a mouse drags.
    const canDrag =
        typeof window !== "undefined" &&
        window.matchMedia("(pointer: fine)").matches;
    const dateFormat = new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
    });
    const documentCount = (f: Folder) =>
        placed.filter(({ paths }) =>
            paths.some((path) => isWithin(path, f.path)),
        ).length;

    const menuRows = menu
        ? rows.filter((row) => menu.keys.includes(row.key))
        : [];
    const openMenu = (row: Row, position: { top: number; left: number }) => {
        const keys = selected.includes(row.key) ? selected : [row.key];
        if (!selected.includes(row.key) && selecting) setSelected([row.key]);
        setMenu({ keys, position });
    };

    const folderName = (f: Folder) => segmentName(f.path.at(-1)!);
    const rowName = (row: Row) =>
        row.folder ? folderName(row.folder) : getItemTitle(row.item);
    const locationsOf = (item: LockerItem) =>
        (placed.find((p) => p.item.id === item.id)?.paths ?? []).map(pathName);
    const isSharedFolder = (f: Folder) =>
        isSharedPath(f.path) ||
        f.collectionIDs.some(
            (id) => collections.find((c) => c.id === id)?.isShared,
        );
    const rowDetail = (row: Row) => {
        const count = row.folder
            ? t("folderDocuments", { count: documentCount(row.folder) })
            : "";
        if (searching) {
            return row.folder
                ? pathName(row.folder.path.slice(0, -1))
                : (locationsOf(row.item)[0] ?? t("folders"));
        }
        if (row.folder) return count;
        const { updatedAt } = row.item;
        const size = itemSize(row.item);
        return [
            updatedAt && dateFormat.format(updatedAt / 1000),
            size !== undefined && sizeText(size),
        ]
            .filter(Boolean)
            .join(" · ");
    };

    const factsFor = (row: Row | undefined): [string, string][] => {
        if (!row) {
            return [[t("folderLocation"), pathName(folder)]];
        }
        if (row.folder) {
            return [
                [t("folderLocation"), pathName(row.folder.path.slice(0, -1))],
                [
                    t("folderContents"),
                    t("folderDocuments", { count: documentCount(row.folder) }),
                ],
            ];
        }
        const { item } = row;
        const size = itemSize(item);
        const facts: [string, string][] = [
            [t("folderLocation"), locationsOf(item).join(", ") || t("folders")],
        ];
        if (item.updatedAt) {
            facts.push([
                t("folderSortDate"),
                dateFormat.format(item.updatedAt / 1000),
            ]);
        }
        if (size !== undefined) {
            facts.push([t("folderSortSize"), sizeText(size)]);
        }
        return facts;
    };

    const commands = (): Command[] => [
        ...(inShared
            ? []
            : [
                  {
                      key: "new",
                      label: t("folderNew"),
                      icon: <CreateNewFolderOutlinedIcon />,
                      run: () => setNaming({ initial: "" }),
                  },
                  {
                      key: "upload",
                      label: t("folderUploadFiles"),
                      icon: <FileUploadOutlinedIcon />,
                      run: () => filesInput.current?.click(),
                  },
                  {
                      key: "upload-folder",
                      label: t("folderUploadFolder"),
                      icon: <FileUploadOutlinedIcon />,
                      run: () => folderInput.current?.click(),
                  },
              ]),
        {
            key: "view",
            label: grid ? t("folderListView") : t("folderGridView"),
            icon: grid ? <ViewListRoundedIcon /> : <GridViewRoundedIcon />,
            run: () => setSettings({ grid: !grid }),
        },
        ...sortKeys.map((key) => ({
            key: `sort-${key}`,
            label: `${t("folderSort")}: ${sortLabel(key)}`,
            icon: <SwapVertRoundedIcon />,
            run: () => chooseSort(key),
        })),
        ...[[], ...allFolders.map((f) => f.path)].map((path) => ({
            key: `f:${JSON.stringify(path)}`,
            label: path.length ? segmentName(path.at(-1)!) : t("folders"),
            hint: path.length ? pathName(path.slice(0, -1)) : undefined,
            icon: <FolderRoundedIcon sx={{ color: "#f5b301" }} />,
            run: () => open(path),
        })),
        ...placed.map(({ item }) => ({
            key: `d:${item.id}`,
            label: getItemTitle(item),
            hint: locationsOf(item)[0] ?? t("folders"),
            icon: (
                <EntryIcon
                    item={item}
                    shared={false}
                    name={getItemTitle(item)}
                    size={28}
                />
            ),
            run: () => onOpenItem(item.id),
        })),
    ];

    const chooseSort = (key: SortKey) =>
        setSettings({
            sort: {
                key,
                // Picking the same order again turns it around. Dates and
                // sizes start with the newest and largest.
                descending:
                    sort.key === key
                        ? !sort.descending
                        : key === "date" || key === "size",
            },
        });

    const showPane = wide && details;

    return (
        <Box
            sx={{
                display: "flex",
                alignItems: "flex-start",
                gap: 2,
                width: "100%",
                maxWidth: showPane ? 1200 : grid ? 1000 : 760,
                mx: "auto",
            }}
        >
            <Box sx={{ flex: 1, minWidth: 0 }}>
                <Box
                    sx={{
                        display: "flex",
                        flexWrap: "wrap",
                        alignItems: "center",
                        justifyContent: "flex-end",
                        gap: 1,
                        mb: 1,
                    }}
                >
                    <Breadcrumbs
                        maxItems={4}
                        // On a phone the path gets a line of its own.
                        sx={{ flex: { xs: "1 0 100%", sm: 1 }, minWidth: 0 }}
                        aria-label={t("folders")}
                    >
                        {[t("folders"), ...folder].map((name, depth) => (
                            <Link
                                key={depth}
                                component="button"
                                underline="hover"
                                color={
                                    depth === folder.length
                                        ? "text.primary"
                                        : "text.secondary"
                                }
                                sx={{ fontWeight: 600, py: 1 }}
                                onClick={() => open(folder.slice(0, depth))}
                                {...dropOn(
                                    `b:${depth}`,
                                    folder.slice(0, depth),
                                )}
                                {...(dropTarget === `b:${depth}` && {
                                    style: {
                                        outline: "2px dashed #1071FF",
                                        borderRadius: 8,
                                    },
                                })}
                            >
                                {segmentName(name)}
                            </Link>
                        ))}
                    </Breadcrumbs>
                    {!inShared && (
                        <>
                            <IconButton
                                aria-label={t("upload")}
                                title={t("upload")}
                                disabled={!!busy}
                                onClick={(event) =>
                                    setUploadAnchor(event.currentTarget)
                                }
                            >
                                <FileUploadOutlinedIcon />
                            </IconButton>
                            <Button
                                color="secondary"
                                startIcon={<CreateNewFolderOutlinedIcon />}
                                disabled={!!busy}
                                onClick={() => setNaming({ initial: "" })}
                                sx={{ flexShrink: 0 }}
                            >
                                {t("folderNew")}
                            </Button>
                        </>
                    )}
                </Box>
                <Box sx={{ display: "flex", alignItems: "center", gap: 0.5 }}>
                    <TextField
                        size="small"
                        hiddenLabel
                        inputRef={searchInput}
                        value={query}
                        placeholder={t("folderSearch")}
                        onChange={(event) => {
                            setQuery(event.target.value);
                            setSelected([]);
                        }}
                        onKeyDown={(event) => {
                            if (event.key === "Escape") {
                                setQuery("");
                                searchInput.current?.blur();
                            } else if (event.key === "ArrowDown") {
                                event.preventDefault();
                                moveFocus("ArrowDown");
                            }
                        }}
                        sx={{ flex: 1, minWidth: 0, mr: 0.5 }}
                        slotProps={{
                            htmlInput: { "aria-label": t("folderSearch") },
                            input: {
                                startAdornment: (
                                    <InputAdornment position="start">
                                        <SearchRoundedIcon fontSize="small" />
                                    </InputAdornment>
                                ),
                            },
                        }}
                    />
                    <IconButton
                        aria-label={t("folderSort")}
                        title={`${t("folderSort")}: ${sortLabel(sort.key)}`}
                        onClick={(event) => setSortAnchor(event.currentTarget)}
                    >
                        <SwapVertRoundedIcon />
                    </IconButton>
                    <IconButton
                        aria-label={
                            grid ? t("folderListView") : t("folderGridView")
                        }
                        title={grid ? t("folderListView") : t("folderGridView")}
                        onClick={() => setSettings({ grid: !grid })}
                    >
                        {grid ? (
                            <ViewListRoundedIcon />
                        ) : (
                            <GridViewRoundedIcon />
                        )}
                    </IconButton>
                    {wide && (
                        <>
                            <IconButton
                                aria-label={t("folderDetails")}
                                title={`${t("folderDetails")} (i)`}
                                aria-pressed={details}
                                color={details ? "primary" : "default"}
                                onClick={() =>
                                    setSettings({ details: !details })
                                }
                            >
                                <InfoOutlinedIcon />
                            </IconButton>
                            <IconButton
                                aria-label={t("folderPalette")}
                                title={`${t("folderPalette")} (Ctrl+K)`}
                                onClick={() => setPalette(true)}
                            >
                                <KeyboardCommandKeyRoundedIcon />
                            </IconButton>
                        </>
                    )}
                </Box>
                <Menu
                    open={!!sortAnchor}
                    anchorEl={sortAnchor}
                    onClose={() => setSortAnchor(undefined)}
                >
                    {sortKeys.map((key) => (
                        <MenuItem
                            key={key}
                            selected={sort.key === key}
                            sx={{ minHeight: 44, minWidth: 160 }}
                            onClick={() => {
                                setSortAnchor(undefined);
                                chooseSort(key);
                            }}
                        >
                            <ListItemText>{sortLabel(key)}</ListItemText>
                            {sort.key === key && (sort.descending ? "↓" : "↑")}
                        </MenuItem>
                    ))}
                </Menu>
                <Menu
                    open={!!uploadAnchor}
                    anchorEl={uploadAnchor}
                    onClose={() => setUploadAnchor(undefined)}
                >
                    <MenuItem
                        sx={{ minHeight: 44 }}
                        onClick={() => {
                            setUploadAnchor(undefined);
                            filesInput.current?.click();
                        }}
                    >
                        {t("folderUploadFiles")}
                    </MenuItem>
                    <MenuItem
                        sx={{ minHeight: 44 }}
                        onClick={() => {
                            setUploadAnchor(undefined);
                            folderInput.current?.click();
                        }}
                    >
                        {t("folderUploadFolder")}
                    </MenuItem>
                </Menu>
                <input
                    ref={filesInput}
                    type="file"
                    multiple
                    hidden
                    data-testid="upload-files"
                    onChange={pickedForUpload}
                />
                <input
                    ref={folderInput}
                    type="file"
                    hidden
                    data-testid="upload-folder"
                    // Not in React's types; the browser then picks a folder.
                    {...{ webkitdirectory: "" }}
                    onChange={pickedForUpload}
                />
                <Box sx={{ height: 4, mb: 0.5 }}>
                    {busy && (
                        <LinearProgress
                            variant={
                                busy.total ? "determinate" : "indeterminate"
                            }
                            value={
                                busy.total ? (busy.done / busy.total) * 100 : 0
                            }
                        />
                    )}
                </Box>
                {error && (
                    <Typography variant="small" sx={{ color: "critical.main" }}>
                        {error}
                    </Typography>
                )}

                {rows.length === 0 && (
                    <Typography
                        sx={{ color: "text.muted", textAlign: "center", py: 6 }}
                    >
                        {searching ? t("folderNoMatches") : t("folderEmpty")}
                    </Typography>
                )}
                <Box
                    ref={listRef}
                    role="grid"
                    aria-multiselectable
                    sx={{
                        pointerEvents: busy ? "none" : "auto",
                        display: "grid",
                        gap: grid ? 1 : 0.5,
                        gridTemplateColumns: grid
                            ? "repeat(auto-fill, minmax(150px, 1fr))"
                            : "minmax(0, 1fr)",
                    }}
                >
                    {rows.map((row) => {
                        const isSelected = selected.includes(row.key);
                        const name = rowName(row);
                        const openRow = () =>
                            row.folder
                                ? open(row.folder.path)
                                : onOpenItem(row.item.id);
                        return (
                            <FolderEntry
                                key={row.key}
                                grid={grid}
                                item={row.item}
                                shared={
                                    !!row.folder && isSharedFolder(row.folder)
                                }
                                name={name}
                                detail={rowDetail(row)}
                                selected={isSelected}
                                selecting={selecting}
                                dropping={dropTarget === row.key}
                                onSelect={(toHere) =>
                                    toHere ? range(row.key) : toggle(row.key)
                                }
                                onMore={(position) => openMenu(row, position)}
                                onFocus={() => setFocused(row.key)}
                                draggable={canDrag && !inShared}
                                onDragStart={(event: React.DragEvent) => {
                                    dragged.current = isSelected
                                        ? selectedRows
                                        : [row];
                                    event.dataTransfer.effectAllowed = "move";
                                    event.dataTransfer.setData(
                                        "text/plain",
                                        name,
                                    );
                                }}
                                onDragEnd={() => {
                                    dragged.current = [];
                                    setDropTarget(undefined);
                                }}
                                {...(row.folder &&
                                    dropOn(row.key, row.folder.path))}
                                {...gestures({
                                    onOpen: openRow,
                                    onToggle: () => toggle(row.key),
                                    onRange: () => range(row.key),
                                    onMenu: (position) =>
                                        openMenu(row, position),
                                })}
                                onKeyDown={(event: React.KeyboardEvent) => {
                                    if (event.target !== event.currentTarget)
                                        return;
                                    if (event.key === "Enter") {
                                        openRow();
                                    } else if (event.key === " ") {
                                        event.preventDefault();
                                        toggle(row.key);
                                    }
                                }}
                            />
                        );
                    })}
                </Box>

                <Snackbar
                    open={!!undo && !selecting}
                    autoHideDuration={10000}
                    anchorOrigin={{ vertical: "bottom", horizontal: "left" }}
                    onClose={(_event, reason) => {
                        if (reason !== "clickaway") setUndo(undefined);
                    }}
                    message={t("folderChanged")}
                    action={
                        <Button
                            onClick={() => {
                                const change = undo!;
                                void run((context) =>
                                    applyUndo(context, change),
                                );
                            }}
                        >
                            {t("folderUndo")}
                        </Button>
                    }
                    sx={{ right: { xs: 80 } }}
                />

                <Menu
                    open={!!menu}
                    onClose={() => setMenu(undefined)}
                    anchorReference="anchorPosition"
                    anchorPosition={menu?.position}
                >
                    {actionsFor(menuRows).map((action) => (
                        <MenuItem
                            key={action.label}
                            onClick={() => {
                                setMenu(undefined);
                                action.run();
                            }}
                            sx={{
                                minHeight: 44,
                                color: action.critical
                                    ? "critical.main"
                                    : undefined,
                            }}
                        >
                            <ListItemIcon sx={{ color: "inherit" }}>
                                {action.icon}
                            </ListItemIcon>
                            <ListItemText>{action.label}</ListItemText>
                        </MenuItem>
                    ))}
                </Menu>

                {selecting && (
                    <Paper
                        elevation={8}
                        role="toolbar"
                        sx={{
                            position: "fixed",
                            zIndex: 1250,
                            left: "50%",
                            transform: "translateX(-50%)",
                            bottom: "max(12px, env(safe-area-inset-bottom))",
                            width: "min(560px, calc(100vw - 16px))",
                            borderRadius: "20px",
                            p: 1,
                        }}
                    >
                        <Box
                            sx={{
                                display: "flex",
                                alignItems: "center",
                                gap: 1,
                            }}
                        >
                            <IconButton
                                aria-label={t("close")}
                                onClick={() => setSelected([])}
                            >
                                <CloseRoundedIcon />
                            </IconButton>
                            <Typography
                                sx={{ flex: 1, fontWeight: 600 }}
                                aria-live="polite"
                            >
                                {busy?.total
                                    ? `${busy.done + 1} / ${busy.total}`
                                    : t("selected_count", {
                                          selected: selectedRows.length,
                                      })}
                            </Typography>
                            <Button
                                color="secondary"
                                onClick={() =>
                                    setSelected(rows.map((row) => row.key))
                                }
                            >
                                {t("select_all")}
                            </Button>
                        </Box>
                        <Box sx={{ display: "flex" }}>
                            {actionsFor(selectedRows).map((action) => (
                                <Button
                                    key={action.label}
                                    color="secondary"
                                    disabled={!!busy}
                                    onClick={action.run}
                                    sx={{
                                        flex: 1,
                                        minWidth: 0,
                                        flexDirection: "column",
                                        fontSize: 12,
                                        backgroundColor: "transparent",
                                        color: action.critical
                                            ? "critical.main"
                                            : "text.primary",
                                    }}
                                >
                                    {action.icon}
                                    {action.label}
                                </Button>
                            ))}
                        </Box>
                    </Paper>
                )}

                {moving && (
                    <FolderPicker
                        folders={folders}
                        excluded={moving.flatMap((row) =>
                            row.folder ? [row.folder.path] : [],
                        )}
                        allowKeep={moving.every((row) => row.item)}
                        onCancel={() => setMoving(undefined)}
                        onChoose={(to, keep) => {
                            setMoving(undefined);
                            void move(moving, to, keep);
                        }}
                    />
                )}

                {naming && (
                    <NameFolderDialog
                        {...naming}
                        onCancel={() => setNaming(undefined)}
                        onSave={(name) => {
                            const { rename } = naming;
                            setNaming(undefined);
                            void run(
                                (context) =>
                                    rename
                                        ? relocateFolder(context, rename, [
                                              ...rename.slice(0, -1),
                                              name,
                                          ])
                                        : createFolder(context, [
                                              ...folder,
                                              name,
                                          ]),
                                { undoable: true },
                            );
                        }}
                    />
                )}

                <Dialog
                    open={!!removing}
                    onClose={() => setRemoving(undefined)}
                    maxWidth="xs"
                >
                    <DialogTitle>{t("folderDeleteTitle")}</DialogTitle>
                    <DialogContent>
                        <Typography>{t("folderDeleteBody")}</Typography>
                    </DialogContent>
                    <DialogActions>
                        <Button
                            color="secondary"
                            onClick={() => setRemoving(undefined)}
                        >
                            {t("cancel")}
                        </Button>
                        <Button
                            color="critical"
                            onClick={() => {
                                const targets = removing ?? [];
                                setRemoving(undefined);
                                void run(async (context) => {
                                    for (const f of targets) {
                                        await removeFolder(context, f.path);
                                    }
                                });
                            }}
                        >
                            {t("delete")}
                        </Button>
                    </DialogActions>
                </Dialog>
                {palette && (
                    <CommandPalette
                        commands={commands()}
                        onClose={() => setPalette(false)}
                    />
                )}

                <Dialog
                    open={!!previewing}
                    onClose={() => setPreviewing(undefined)}
                    fullWidth
                    maxWidth="md"
                    fullScreen={phone}
                >
                    {previewing && (
                        <>
                            <DialogTitle sx={{ wordBreak: "break-word" }}>
                                {getItemTitle(previewing)}
                            </DialogTitle>
                            <DialogContent>
                                <PreviewContent
                                    item={previewing}
                                    height="70vh"
                                />
                            </DialogContent>
                            <DialogActions>
                                <Button
                                    color="secondary"
                                    onClick={() => void download([previewing])}
                                >
                                    {t("download")}
                                </Button>
                                <Button
                                    color="accent"
                                    onClick={() => setPreviewing(undefined)}
                                >
                                    {t("close")}
                                </Button>
                            </DialogActions>
                        </>
                    )}
                </Dialog>
            </Box>

            {showPane && (
                <DetailPane
                    item={current?.item}
                    shared={!!current?.folder && isSharedFolder(current.folder)}
                    name={
                        current
                            ? rowName(current)
                            : segmentName(folder.at(-1) ?? t("folders"))
                    }
                    facts={factsFor(current)}
                    actions={
                        current
                            ? [
                                  ...(current.item
                                      ? [
                                            {
                                                label: t("folderOpen"),
                                                icon: <FileOpenOutlinedIcon />,
                                                run: () =>
                                                    onOpenItem(current.item.id),
                                            },
                                        ]
                                      : []),
                                  ...actionsFor([current]),
                              ]
                            : []
                    }
                />
            )}
        </Box>
    );
};

const NameFolderDialog: React.FC<
    NameDialog & { onCancel: () => void; onSave: (name: string) => void }
> = ({ rename, initial, onCancel, onSave }) => {
    const [name, setName] = useState(initial);
    const problem = folderNameProblem(name);
    return (
        <Dialog open onClose={onCancel} fullWidth maxWidth="xs">
            <DialogTitle>
                {rename ? t("folderRename") : t("folderNew")}
            </DialogTitle>
            <Box
                component="form"
                onSubmit={(event) => {
                    event.preventDefault();
                    if (!problem) onSave(name.trim());
                }}
            >
                <DialogContent>
                    <TextField
                        autoFocus
                        fullWidth
                        value={name}
                        onChange={(event) => setName(event.target.value)}
                        error={problem === "slash"}
                        helperText={
                            problem === "slash"
                                ? t("folderNameSlash")
                                : undefined
                        }
                    />
                </DialogContent>
                <DialogActions>
                    <Button color="secondary" onClick={onCancel}>
                        {t("cancel")}
                    </Button>
                    <Button type="submit" color="accent" disabled={!!problem}>
                        {t("save")}
                    </Button>
                </DialogActions>
            </Box>
        </Dialog>
    );
};
