import CreateNewFolderOutlinedIcon from "@mui/icons-material/CreateNewFolderOutlined";
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import HomeRoundedIcon from "@mui/icons-material/HomeRounded";
import {
    Box,
    Button,
    Dialog,
    DialogActions,
    DialogContent,
    DialogTitle,
    List,
    ListItemButton,
    ListItemIcon,
    ListItemText,
    TextField,
} from "@mui/material";
import { t } from "i18next";
import React, { useState } from "react";
import {
    folderNameProblem,
    isWithin,
    samePath,
    type Folder,
    type FolderPath,
} from "./folder-paths";

/** Choose a destination from the folder tree, or make a new one there. */
export const FolderPicker: React.FC<{
    folders: Folder[];
    /** Folders that are being moved, and so cannot be the destination. */
    excluded: FolderPath[];
    allowKeep: boolean;
    onCancel: () => void;
    onChoose: (to: FolderPath, keep: boolean) => void;
}> = ({ folders, excluded, allowKeep, onCancel, onChoose }) => {
    const [chosen, setChosen] = useState<FolderPath>();
    const [name, setName] = useState<string>();

    const choices: FolderPath[] = [
        [],
        ...folders
            .map((folder) => folder.path)
            .filter((path) => !excluded.some((e) => isWithin(path, e))),
    ];
    const newName = name?.trim();
    const target =
        chosen &&
        (newName ? [...chosen, newName] : name === undefined && chosen);

    return (
        <Dialog open onClose={onCancel} fullWidth maxWidth="xs">
            <DialogTitle>{t("folderMoveTo")}</DialogTitle>
            <DialogContent sx={{ px: 1 }}>
                <List dense sx={{ maxHeight: "45vh", overflowY: "auto" }}>
                    {choices.map((path) => (
                        <ListItemButton
                            key={JSON.stringify(path)}
                            selected={!!chosen && samePath(chosen, path)}
                            onClick={() => setChosen(path)}
                            sx={{
                                minHeight: 44,
                                borderRadius: "10px",
                                pl: 2 + Math.max(path.length - 1, 0) * 3,
                            }}
                        >
                            <ListItemIcon sx={{ minWidth: 36 }}>
                                {path.length === 0 ? (
                                    <HomeRoundedIcon />
                                ) : (
                                    <FolderRoundedIcon
                                        sx={{ color: "#f5b301" }}
                                    />
                                )}
                            </ListItemIcon>
                            <ListItemText
                                primary={
                                    path[path.length - 1] ?? t("folderTopLevel")
                                }
                            />
                        </ListItemButton>
                    ))}
                </List>
                <Box sx={{ px: 1 }}>
                    {name === undefined ? (
                        <Button
                            color="secondary"
                            startIcon={<CreateNewFolderOutlinedIcon />}
                            disabled={!chosen}
                            onClick={() => setName("")}
                        >
                            {t("folderNew")}
                        </Button>
                    ) : (
                        <TextField
                            autoFocus
                            fullWidth
                            label={t("folderNew")}
                            value={name}
                            error={folderNameProblem(name) === "slash"}
                            helperText={
                                folderNameProblem(name) === "slash"
                                    ? t("folderNameSlash")
                                    : undefined
                            }
                            onChange={(event) => setName(event.target.value)}
                        />
                    )}
                </Box>
            </DialogContent>
            <DialogActions sx={{ flexWrap: "wrap", gap: 1 }}>
                <Button color="secondary" onClick={onCancel}>
                    {t("cancel")}
                </Button>
                {allowKeep && (
                    <Button
                        color="secondary"
                        disabled={
                            !target ||
                            target.length === 0 ||
                            !!(name && folderNameProblem(name))
                        }
                        onClick={() => target && onChoose(target, true)}
                    >
                        {t("folderAddHere")}
                    </Button>
                )}
                <Button
                    color="accent"
                    disabled={!target || !!(name && folderNameProblem(name))}
                    onClick={() => target && onChoose(target, false)}
                >
                    {t("folderMoveHere")}
                </Button>
            </DialogActions>
        </Dialog>
    );
};
