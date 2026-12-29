import { lockerItemIcon } from "@/components/items/locker-item-icons";
import { getItemTitle, type LockerItem } from "@/types";
import { Box, CircularProgress, Typography } from "@mui/material";
import { t } from "i18next";
import React from "react";
import { useFilePreview } from "./file-preview";

/** The contents of a file where they can be shown, else its large symbol. */
export const PreviewContent: React.FC<{
    item: LockerItem;
    height: string | number;
}> = ({ item, height }) => {
    const preview = useFilePreview(item);
    const name = getItemTitle(item);
    return (
        <Box
            data-testid="preview"
            sx={{
                height,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                borderRadius: "12px",
                overflow: "hidden",
                backgroundColor: "fill.faint",
            }}
        >
            {!preview ? (
                lockerItemIcon(item.type, { fileName: name, size: 64 })
            ) : preview.state === "loading" ? (
                <CircularProgress size={28} />
            ) : preview.state === "failed" ? (
                <Typography sx={{ color: "text.muted" }}>
                    {t("folderPreviewFailed")}
                </Typography>
            ) : preview.kind === "image" ? (
                <Box
                    component="img"
                    src={preview.url}
                    alt={name}
                    sx={{
                        maxWidth: "100%",
                        maxHeight: "100%",
                        objectFit: "contain",
                    }}
                />
            ) : preview.kind === "pdf" ? (
                <Box
                    component="iframe"
                    src={preview.url}
                    title={name}
                    sx={{ width: "100%", height: "100%", border: 0 }}
                />
            ) : (
                <Box
                    component="pre"
                    sx={{
                        m: 0,
                        p: 1.5,
                        width: "100%",
                        height: "100%",
                        overflow: "auto",
                        fontSize: 12,
                        whiteSpace: "pre-wrap",
                        wordBreak: "break-word",
                    }}
                >
                    {preview.text}
                </Box>
            )}
        </Box>
    );
};
