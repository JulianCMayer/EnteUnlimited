import FolderRoundedIcon from "@mui/icons-material/FolderRounded";
import ViewListRoundedIcon from "@mui/icons-material/ViewListRounded";
import { Box, Switch, Tooltip } from "@mui/material";
import { t } from "i18next";
import React from "react";

const Thumb: React.FC<{ icon: typeof FolderRoundedIcon; color: string }> = ({
    icon: Icon,
    color,
}) => (
    <Box
        sx={{
            width: 22,
            height: 22,
            borderRadius: "50%",
            backgroundColor: "#fff",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            boxShadow: "0 1px 3px rgba(0,0,0,0.35)",
        }}
    >
        <Icon sx={{ fontSize: 15, color }} />
    </Box>
);

/** Switch in the header between the flat list and the folders. */
export const ViewSwitch: React.FC<{
    folders: boolean;
    onChange: (folders: boolean) => void;
}> = ({ folders, onChange }) => (
    <Tooltip title={folders ? t("folders") : t("allDocuments")}>
        <Switch
            checked={folders}
            onChange={(_event, checked) => onChange(checked)}
            icon={<Thumb icon={ViewListRoundedIcon} color="#6b7280" />}
            checkedIcon={<Thumb icon={FolderRoundedIcon} color="#0056CC" />}
            slotProps={{ input: { "aria-label": t("folders") } }}
            sx={{
                width: 58,
                height: 38,
                p: "7px 5px",
                "& .MuiSwitch-switchBase": { p: "8px" },
                "& .MuiSwitch-switchBase.Mui-checked": {
                    transform: "translateX(20px)",
                },
                "& .MuiSwitch-switchBase + .MuiSwitch-track": {
                    borderRadius: "12px",
                    backgroundColor: "#9ca3af",
                    opacity: 1,
                },
                "& .MuiSwitch-switchBase.Mui-checked + .MuiSwitch-track": {
                    backgroundColor: "#7ec0ff",
                    opacity: 1,
                },
            }}
        />
    </Tooltip>
);
