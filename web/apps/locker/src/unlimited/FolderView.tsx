import { lockerItemIcon } from "@/components/items/locker-item-icons";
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
import FileUploadOutlinedIcon from "@mui/icons-material/FileUploadOutlined";
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import FolderSharedRoundedIcon from "@mui/icons-material/FolderSharedRounded";
import MoreHorizRoundedIcon from "@mui/icons-material/MoreHorizRounded";
import PersonAddAlt1OutlinedIcon from "@mui/icons-material/PersonAddAlt1Outlined";
import {
    Box,
    Breadcrumbs,
    Button,
    Checkbox,
    Dialog,
    DialogActions,
    DialogContent,
    DialogTitle,
    IconButton,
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
} from "@mui/material";
import log from "ente-base/log";
import { t } from "i18next";
import React, { useEffect, useMemo, useRef, useState } from "react";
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
import { FolderPicker } from "./FolderPicker";
import { migrateLegacyFolders, needsMigration } from "./legacy-folders";
import { useRowGestures } from "./use-row-gestures";

type Row =
    | { key: string; folder: Folder; item?: undefined }
    | { key: string; item: LockerItem; folder?: undefined };

interface NameDialog {
    rename?: FolderPath;
    initial: string;
}

interface Action {
    label: string;
    icon: React.ReactNode;
    run: () => void;
    critical?: boolean;
}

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

    const folders = useMemo(
        () => buildFolders(folderCollections(collections, currentUserID)),
        [collections, currentUserID],
    );
    const placed = useMemo(
        () =>
            items.map((item) => ({
                item,
                paths: foldersOfDocument(folders, item.collectionIDs),
            })),
        [folders, items],
    );
    const rows = useMemo<Row[]>(
        () => [
            ...subfoldersOf(folders, folder).map((f) => ({
                key: `f:${JSON.stringify(f.path)}`,
                folder: f,
            })),
            ...placed
                .filter(({ paths }) =>
                    folder.length === 0
                        ? paths.length === 0
                        : paths.some((path) => samePath(path, folder)),
                )
                .map(({ item }) => item)
                .sort((a, b) => getItemTitle(a).localeCompare(getItemTitle(b)))
                .map((item) => ({ key: `d:${item.id}`, item })),
        ],
        [folder, folders, placed],
    );
    const selectedRows = rows.filter((row) => selected.includes(row.key));
    const selecting = selectedRows.length > 0;
    const gestures = useRowGestures(selecting);

    const open = (path: FolderPath) => {
        onFolderChange(path);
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
    const dropOn = (key: string, path: FolderPath) => ({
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

    const actionsFor = (targets: Row[]): Action[] => {
        const actions: Action[] = [];
        const documents = targets.flatMap((row) => row.item ?? []);
        const targetFolders = targets.flatMap((row) => row.folder ?? []);
        const only = targets.length === 1 ? targets[0] : undefined;
        const allOwn = documents.every((item) =>
            isLockerItemOwner(item, currentUserID),
        );
        const downloadable = documents.filter(
            (item) => item.type === "file" && hasDownloadableObject(item),
        );

        if (allOwn) {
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
        if (only?.folder) {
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
        } else if (documents.length === 0) {
            actions.push({
                label: t("delete"),
                icon: <DeleteOutlineRoundedIcon />,
                critical: true,
                run: () => setRemoving(targetFolders),
            });
        }
        return actions;
    };

    const dialogOpen = !!(moving || naming || removing || menu);
    useEffect(() => {
        const onKeyDown = (event: KeyboardEvent) => {
            const target = event.target as HTMLElement;
            if (
                dialogOpen ||
                target.closest("input, textarea, [role=dialog]")
            ) {
                return;
            }
            const critical = actionsFor(selectedRows).find((a) => a.critical);
            if (event.key === "Escape") {
                setSelected([]);
            } else if ((event.ctrlKey || event.metaKey) && event.key === "a") {
                event.preventDefault();
                setSelected(rows.map((row) => row.key));
            } else if (event.key === "Delete" && selecting) {
                critical?.run();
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

    return (
        <Box sx={{ width: "100%", maxWidth: 760, mx: "auto" }}>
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
                            {...dropOn(`b:${depth}`, folder.slice(0, depth))}
                            {...(dropTarget === `b:${depth}` && {
                                style: {
                                    outline: "2px dashed #1071FF",
                                    borderRadius: 8,
                                },
                            })}
                        >
                            {name}
                        </Link>
                    ))}
                </Breadcrumbs>
                <IconButton
                    aria-label={t("upload")}
                    title={t("upload")}
                    disabled={!!busy}
                    onClick={(event) => setUploadAnchor(event.currentTarget)}
                >
                    <FileUploadOutlinedIcon />
                </IconButton>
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
                <Button
                    color="secondary"
                    startIcon={<CreateNewFolderOutlinedIcon />}
                    disabled={!!busy}
                    onClick={() => setNaming({ initial: "" })}
                    sx={{ flexShrink: 0 }}
                >
                    {t("folderNew")}
                </Button>
            </Box>

            <Box sx={{ height: 4, mb: 0.5 }}>
                {busy && (
                    <LinearProgress
                        variant={busy.total ? "determinate" : "indeterminate"}
                        value={busy.total ? (busy.done / busy.total) * 100 : 0}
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
                    {t("folderEmpty")}
                </Typography>
            )}
            <Box
                role="grid"
                aria-multiselectable
                sx={{ pointerEvents: busy ? "none" : "auto" }}
            >
                {rows.map((row) => {
                    const isSelected = selected.includes(row.key);
                    const name = row.folder
                        ? row.folder.path[row.folder.path.length - 1]!
                        : getItemTitle(row.item);
                    const isShared = row.folder?.collectionIDs.some(
                        (id) => collections.find((c) => c.id === id)?.isShared,
                    );
                    const updated = row.item?.updatedAt;
                    return (
                        <Box
                            key={row.key}
                            role="row"
                            aria-selected={isSelected}
                            tabIndex={0}
                            draggable={canDrag}
                            onDragStart={(event: React.DragEvent) => {
                                dragged.current = isSelected
                                    ? selectedRows
                                    : [row];
                                event.dataTransfer.effectAllowed = "move";
                                event.dataTransfer.setData("text/plain", name);
                            }}
                            onDragEnd={() => {
                                dragged.current = [];
                                setDropTarget(undefined);
                            }}
                            {...(row.folder &&
                                dropOn(row.key, row.folder.path))}
                            {...gestures({
                                onOpen: () =>
                                    row.folder
                                        ? open(row.folder.path)
                                        : onOpenItem(row.item.id),
                                onToggle: () => toggle(row.key),
                                onRange: () => range(row.key),
                                onMenu: (position) => openMenu(row, position),
                            })}
                            onKeyDown={(event: React.KeyboardEvent) => {
                                if (event.target !== event.currentTarget)
                                    return;
                                if (event.key === "Enter") {
                                    if (row.folder) open(row.folder.path);
                                    else onOpenItem(row.item.id);
                                } else if (event.key === " ") {
                                    event.preventDefault();
                                    toggle(row.key);
                                }
                            }}
                            sx={{
                                display: "flex",
                                alignItems: "center",
                                gap: 1,
                                minHeight: 60,
                                px: 1,
                                mb: 0.5,
                                borderRadius: "16px",
                                cursor: "pointer",
                                userSelect: "none",
                                WebkitUserSelect: "none",
                                WebkitTouchCallout: "none",
                                outline:
                                    dropTarget === row.key
                                        ? "2px dashed #1071FF"
                                        : "none",
                                backgroundColor: isSelected
                                    ? "rgba(16, 113, 255, 0.14)"
                                    : "background.paper",
                                "&:hover": {
                                    backgroundColor: isSelected
                                        ? "rgba(16, 113, 255, 0.18)"
                                        : "fill.faintHover",
                                },
                                // With a mouse, checkboxes appear on hover.
                                "@media (hover: hover)": {
                                    "& .row-check": {
                                        opacity: selecting ? 1 : 0,
                                    },
                                    "&:hover .row-check, & .row-check:focus-within":
                                        { opacity: 1 },
                                },
                            }}
                        >
                            <Checkbox
                                className="row-check"
                                checked={isSelected}
                                slotProps={{ input: { "aria-label": name } }}
                                onPointerDown={(e) => e.stopPropagation()}
                                onClick={(event) => {
                                    event.stopPropagation();
                                    if (event.shiftKey) range(row.key);
                                    else toggle(row.key);
                                }}
                            />
                            {row.folder ? (
                                isShared ? (
                                    <FolderSharedRoundedIcon
                                        sx={{ fontSize: 34, color: "#f5b301" }}
                                    />
                                ) : (
                                    <FolderRoundedIcon
                                        sx={{ fontSize: 34, color: "#f5b301" }}
                                    />
                                )
                            ) : (
                                <Box
                                    sx={{
                                        width: 34,
                                        display: "flex",
                                        justifyContent: "center",
                                    }}
                                >
                                    {lockerItemIcon(row.item.type, {
                                        fileName: name,
                                        size: 24,
                                    })}
                                </Box>
                            )}
                            <Box sx={{ flex: 1, minWidth: 0 }}>
                                <Typography noWrap sx={{ fontWeight: 600 }}>
                                    {name}
                                </Typography>
                                <Typography
                                    variant="mini"
                                    noWrap
                                    sx={{ color: "text.muted" }}
                                >
                                    {row.folder
                                        ? t("folderDocuments", {
                                              count: documentCount(row.folder),
                                          })
                                        : updated &&
                                          dateFormat.format(updated / 1000)}
                                </Typography>
                            </Box>
                            <IconButton
                                aria-label={`${t("more")}: ${name}`}
                                onPointerDown={(e) => e.stopPropagation()}
                                onClick={(event) => {
                                    event.stopPropagation();
                                    const { bottom, right } =
                                        event.currentTarget.getBoundingClientRect();
                                    openMenu(row, { top: bottom, left: right });
                                }}
                            >
                                <MoreHorizRoundedIcon />
                            </IconButton>
                        </Box>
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
                            void run((context) => applyUndo(context, change));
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
                    <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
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
                                    : createFolder(context, [...folder, name]),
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
