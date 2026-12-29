import { TextField } from "@mui/material";
import { t } from "i18next";
import React from "react";

export const CollectionSearchField: React.FC<{
    value: string;
    onChange: (value: string) => void;
}> = ({ value, onChange }) => (
    <TextField
        fullWidth
        size="small"
        type="search"
        value={value}
        placeholder={t("searchCollections")}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
            // Menus treat typed letters as jumps to an entry, and Enter must
            // not submit the surrounding form.
            if (event.key !== "Escape" && event.key !== "Tab") {
                event.stopPropagation();
            }
            if (event.key === "Enter") event.preventDefault();
        }}
        slotProps={{ htmlInput: { "aria-label": t("searchCollections") } }}
    />
);
