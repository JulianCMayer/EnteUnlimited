import { getItemTitle, type LockerCollection, type LockerItem } from "@/types";
import {
    Box,
    Breadcrumbs,
    Button,
    Dialog,
    DialogActions,
    DialogContent,
    DialogTitle,
    Link,
    List,
    ListItem,
    ListItemButton,
    ListItemText,
    TextField,
    Typography,
} from "@mui/material";
import { t } from "i18next";
import React, { useState } from "react";
import { applyFolderChanges } from "./folder-actions";
import {
    folderContents,
    formatFolderPath,
    isBelowFolder,
    moveFolder,
    parseFolderPaths,
    type FolderPath,
} from "./folder-paths";

export const FolderViewToggle: React.FC<{
    open: boolean;
    onToggle: () => void;
}> = ({ open, onToggle }) => (
    <Box sx={{ display: "flex", justifyContent: "flex-end", mb: 1 }}>
        <Button color="secondary" aria-pressed={open} onClick={onToggle}>
            {open ? t("allDocuments") : t("folders")}
        </Button>
    </Box>
);

type Editing = { item: LockerItem } | { folder: FolderPath };

export const FolderView: React.FC<{
    items: LockerItem[];
    collections: LockerCollection[];
    currentUserID: number | undefined;
    onOpenItem: (itemID: number) => void;
    onChanged: () => void | Promise<void>;
}> = ({ items, collections, currentUserID, onOpenItem, onChanged }) => {
    const [folder, setFolder] = useState<FolderPath>([]);
    const [editing, setEditing] = useState<Editing | null>(null);
    const [text, setText] = useState("");
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const { subfolders, documents } = folderContents(items, folder);
    const isOwn = (item: LockerItem) =>
        (item.ownerID ?? currentUserID) === currentUserID;

    const edit = (next: Editing) => {
        setEditing(next);
        setError(null);
        setText(
            "item" in next
                ? (next.item.folderPaths ?? []).map(formatFolderPath).join("\n")
                : formatFolderPath(next.folder),
        );
    };

    const save = async () => {
        if (!editing || currentUserID === undefined) return;
        const paths = parseFolderPaths(text);
        const changes =
            "item" in editing
                ? [{ item: editing.item, paths }]
                : items
                      .filter(
                          (item) =>
                              isOwn(item) &&
                              isBelowFolder(
                                  item.folderPaths ?? [],
                                  editing.folder,
                              ),
                      )
                      .map((item) => ({
                          item,
                          paths: moveFolder(
                              item.folderPaths ?? [],
                              editing.folder,
                              paths[0]!,
                          ),
                      }));
        setSaving(true);
        setError(null);
        try {
            await applyFolderChanges(changes, collections, currentUserID);
            if ("folder" in editing) setFolder(paths[0]!);
            setEditing(null);
        } catch (e) {
            setError(e instanceof Error ? e.message : String(e));
        } finally {
            setSaving(false);
            await onChanged();
        }
    };

    return (
        <Box sx={{ width: "100%", maxWidth: 720, mx: "auto" }}>
            <Box sx={{ display: "flex", alignItems: "center", gap: 2, mb: 1 }}>
                <Breadcrumbs sx={{ flex: 1, minWidth: 0 }}>
                    {[t("folders"), ...folder].map((name, depth) => (
                        <Link
                            key={depth}
                            component="button"
                            underline="hover"
                            color="inherit"
                            onClick={() => setFolder(folder.slice(0, depth))}
                        >
                            {name}
                        </Link>
                    ))}
                </Breadcrumbs>
                {folder.length > 0 && (
                    <Button color="secondary" onClick={() => edit({ folder })}>
                        {t("moveFolder")}
                    </Button>
                )}
            </Box>
            <List>
                {subfolders.map(({ name, count }) => (
                    <ListItem key={name} disablePadding>
                        <ListItemButton
                            onClick={() => setFolder([...folder, name])}
                        >
                            <ListItemText
                                primary={`📁 ${name}`}
                                secondary={new Intl.NumberFormat().format(
                                    count,
                                )}
                            />
                        </ListItemButton>
                    </ListItem>
                ))}
            </List>
            {folder.length === 0 && documents.length > 0 && (
                <Typography variant="small" sx={{ color: "text.muted" }}>
                    {t("unsorted")}
                </Typography>
            )}
            <List>
                {documents.map((item) => (
                    <ListItem
                        key={item.id}
                        disablePadding
                        secondaryAction={
                            isOwn(item) && (
                                <Button
                                    color="secondary"
                                    onClick={() => edit({ item })}
                                >
                                    {t("moveToFolder")}
                                </Button>
                            )
                        }
                    >
                        <ListItemButton
                            sx={{ pr: "140px !important" }}
                            onClick={() => onOpenItem(item.id)}
                        >
                            <ListItemText
                                primary={getItemTitle(item)}
                                slotProps={{ primary: { noWrap: true } }}
                            />
                        </ListItemButton>
                    </ListItem>
                ))}
            </List>

            <Dialog
                open={editing !== null}
                onClose={saving ? undefined : () => setEditing(null)}
                fullWidth
                maxWidth="xs"
            >
                <DialogTitle>
                    {editing && "folder" in editing
                        ? t("moveFolder")
                        : t("moveToFolder")}
                </DialogTitle>
                <DialogContent>
                    <TextField
                        autoFocus
                        fullWidth
                        multiline={!!editing && "item" in editing}
                        minRows={editing && "item" in editing ? 3 : 1}
                        value={text}
                        onChange={(event) => setText(event.target.value)}
                        placeholder="Tax / 2026 / Receipts"
                        helperText={
                            editing && "item" in editing
                                ? t("folderPathsHint")
                                : t("folderPathHint")
                        }
                    />
                    {error && (
                        <Typography
                            variant="small"
                            sx={{ color: "critical.main" }}
                        >
                            {error}
                        </Typography>
                    )}
                </DialogContent>
                <DialogActions>
                    <Button
                        color="secondary"
                        disabled={saving}
                        onClick={() => setEditing(null)}
                    >
                        {t("cancel")}
                    </Button>
                    <Button
                        color="accent"
                        disabled={
                            saving ||
                            (!!editing &&
                                "folder" in editing &&
                                parseFolderPaths(text).length !== 1)
                        }
                        onClick={() => void save()}
                    >
                        {t("save")}
                    </Button>
                </DialogActions>
            </Dialog>
        </Box>
    );
};
