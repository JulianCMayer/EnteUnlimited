import { lockerItemIcon } from "@/components/items/locker-item-icons";
import type { LockerItem } from "@/types";
import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import FolderSharedRoundedIcon from "@mui/icons-material/FolderSharedRounded";
import MoreHorizRoundedIcon from "@mui/icons-material/MoreHorizRounded";
import {
    Box,
    Checkbox,
    IconButton,
    Typography,
    type BoxProps,
} from "@mui/material";
import { t } from "i18next";
import React from "react";

export interface EntryIconProps {
    item: LockerItem | undefined;
    shared: boolean;
    name: string;
    size: number;
}

export const EntryIcon: React.FC<EntryIconProps> = ({
    item,
    shared,
    name,
    size,
}) => {
    if (item) {
        return lockerItemIcon(item.type, {
            fileName: name,
            size: Math.round(size * 0.72),
        });
    }
    const Icon = shared ? FolderSharedRoundedIcon : FolderRoundedIcon;
    return <Icon sx={{ fontSize: size, color: "#f5b301" }} />;
};

/** One folder or document, as a line of the list or a tile of the grid. */
export const FolderEntry: React.FC<
    Omit<BoxProps, "onSelect"> & {
        grid: boolean;
        item: LockerItem | undefined;
        shared: boolean;
        name: string;
        detail: React.ReactNode;
        selected: boolean;
        selecting: boolean;
        dropping: boolean;
        onSelect: (range: boolean) => void;
        onMore: (position: { top: number; left: number }) => void;
    }
> = ({
    grid,
    item,
    shared,
    name,
    detail,
    selected,
    selecting,
    dropping,
    onSelect,
    onMore,
    ...props
}) => {
    const check = (
        <Checkbox
            className="row-check"
            checked={selected}
            slotProps={{ input: { "aria-label": name } }}
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(event) => {
                event.stopPropagation();
                onSelect(event.shiftKey);
            }}
            sx={grid ? { position: "absolute", top: 2, left: 2 } : undefined}
        />
    );
    const more = (
        <IconButton
            aria-label={`${t("more")}: ${name}`}
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(event) => {
                event.stopPropagation();
                const { bottom, right } =
                    event.currentTarget.getBoundingClientRect();
                onMore({ top: bottom, left: right });
            }}
            sx={grid ? { position: "absolute", top: 2, right: 2 } : undefined}
        >
            <MoreHorizRoundedIcon />
        </IconButton>
    );
    const icon = (
        <Box sx={{ width: grid ? "auto" : 34, display: "flex", flexShrink: 0 }}>
            <EntryIcon
                item={item}
                shared={shared}
                name={name}
                size={grid ? 64 : 34}
            />
        </Box>
    );
    return (
        <Box
            role="row"
            data-row
            aria-selected={selected}
            tabIndex={0}
            {...props}
            sx={{
                position: "relative",
                display: "flex",
                flexDirection: grid ? "column" : "row",
                alignItems: "center",
                justifyContent: grid ? "flex-end" : "flex-start",
                gap: 1,
                minWidth: 0,
                minHeight: grid ? 148 : 60,
                px: 1,
                py: grid ? 1.5 : 0,
                borderRadius: "16px",
                cursor: "pointer",
                userSelect: "none",
                WebkitUserSelect: "none",
                WebkitTouchCallout: "none",
                outline: dropping ? "2px dashed #1071FF" : undefined,
                backgroundColor: selected
                    ? "rgba(16, 113, 255, 0.14)"
                    : "background.paper",
                "&:hover": {
                    backgroundColor: selected
                        ? "rgba(16, 113, 255, 0.18)"
                        : "fill.faintHover",
                },
                "&:focus-visible": { outline: "2px solid #1071FF" },
                // With a mouse, checkboxes appear on hover.
                "@media (hover: hover)": {
                    "& .row-check": { opacity: selecting ? 1 : 0 },
                    "&:hover .row-check, & .row-check:focus-within": {
                        opacity: 1,
                    },
                },
            }}
        >
            {!grid && check}
            {icon}
            <Box
                sx={{
                    flex: grid ? "none" : 1,
                    width: grid ? "100%" : "auto",
                    minWidth: 0,
                    textAlign: grid ? "center" : "left",
                }}
            >
                <Typography noWrap title={name} sx={{ fontWeight: 600 }}>
                    {name}
                </Typography>
                <Typography
                    variant="mini"
                    component="p"
                    noWrap
                    sx={{ color: "text.muted" }}
                >
                    {detail}
                </Typography>
            </Box>
            {grid && check}
            {more}
        </Box>
    );
};
