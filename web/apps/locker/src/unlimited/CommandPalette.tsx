import {
    Box,
    Dialog,
    InputBase,
    ListItemIcon,
    ListItemText,
    MenuItem,
    MenuList,
    Typography,
} from "@mui/material";
import { t } from "i18next";
import React, { useState } from "react";
import { matchesQuery } from "./folder-sort";

export interface Command {
    key: string;
    label: string;
    /** Where it is, shown under the label. */
    hint?: string;
    icon: React.ReactNode;
    run: () => void;
}

const shown = 50;

/** Jump to any folder or document, or run a command, by typing. */
export const CommandPalette: React.FC<{
    commands: Command[];
    onClose: () => void;
}> = ({ commands, onClose }) => {
    const [query, setQuery] = useState("");
    const [index, setIndex] = useState(0);
    const matches = commands
        .filter((c) => matchesQuery(`${c.label} ${c.hint ?? ""}`, query))
        .slice(0, shown);
    const choose = (command: Command | undefined) => {
        if (!command) return;
        onClose();
        command.run();
    };
    return (
        <Dialog
            open
            onClose={onClose}
            fullWidth
            maxWidth="sm"
            sx={{ "& .MuiDialog-container": { alignItems: "flex-start" } }}
        >
            <InputBase
                autoFocus
                value={query}
                placeholder={t("folderPalettePlaceholder")}
                inputProps={{ "aria-label": t("folderPalette") }}
                sx={{ px: 2, py: 1.5 }}
                onChange={(event) => {
                    setQuery(event.target.value);
                    setIndex(0);
                }}
                onKeyDown={(event) => {
                    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
                    if (step) {
                        event.preventDefault();
                        const next =
                            (index + step + matches.length) %
                            Math.max(matches.length, 1);
                        setIndex(next);
                        document
                            .getElementById(`command-${next}`)
                            ?.scrollIntoView({ block: "nearest" });
                    } else if (event.key === "Enter") {
                        event.preventDefault();
                        choose(matches[index]);
                    }
                }}
            />
            <Box sx={{ maxHeight: "50vh", overflow: "auto" }}>
                {matches.length === 0 && (
                    <Typography sx={{ color: "text.muted", p: 2 }}>
                        {t("folderNoMatches")}
                    </Typography>
                )}
                <MenuList>
                    {matches.map((command, i) => (
                        <MenuItem
                            key={command.key}
                            id={`command-${i}`}
                            selected={i === index}
                            onClick={() => choose(command)}
                            sx={{ minHeight: 48 }}
                        >
                            <ListItemIcon>{command.icon}</ListItemIcon>
                            <ListItemText
                                primary={command.label}
                                secondary={command.hint}
                                slotProps={{
                                    primary: { noWrap: true },
                                    secondary: { noWrap: true },
                                }}
                            />
                        </MenuItem>
                    ))}
                </MenuList>
            </Box>
        </Dialog>
    );
};
