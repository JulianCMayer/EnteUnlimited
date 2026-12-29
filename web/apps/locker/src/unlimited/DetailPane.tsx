import type { LockerItem } from "@/types";
import { Box, Button, Typography } from "@mui/material";
import React from "react";
import { EntryIcon } from "./FolderEntry";
import { PreviewContent } from "./PreviewContent";

export interface DetailAction {
    label: string;
    icon: React.ReactNode;
    run: () => void;
    critical?: boolean;
}

/** Preview, facts and actions of one entry, beside the list on wide screens. */
export const DetailPane: React.FC<{
    item: LockerItem | undefined;
    shared: boolean;
    name: string;
    facts: [string, string][];
    actions: DetailAction[];
}> = ({ item, shared, name, facts, actions }) => (
    <Box
        component="aside"
        sx={{
            width: 320,
            flexShrink: 0,
            position: "sticky",
            top: 16,
            maxHeight: "calc(100vh - 32px)",
            overflow: "auto",
            p: 2,
            borderRadius: "20px",
            backgroundColor: "background.paper",
        }}
    >
        {item ? (
            <PreviewContent item={item} height={260} />
        ) : (
            <Box sx={{ display: "flex", justifyContent: "center", py: 2 }}>
                <EntryIcon
                    item={undefined}
                    shared={shared}
                    name={name}
                    size={96}
                />
            </Box>
        )}
        <Typography sx={{ fontWeight: 600, my: 1.5, wordBreak: "break-word" }}>
            {name}
        </Typography>
        {facts.map(([label, value]) => (
            <Box key={label} sx={{ mb: 1 }}>
                <Typography variant="mini" sx={{ color: "text.muted" }}>
                    {label}
                </Typography>
                <Typography variant="small" sx={{ wordBreak: "break-word" }}>
                    {value}
                </Typography>
            </Box>
        ))}
        <Box sx={{ display: "flex", flexDirection: "column", mt: 1 }}>
            {actions.map((action) => (
                <Button
                    key={action.label}
                    color="secondary"
                    startIcon={action.icon}
                    onClick={action.run}
                    sx={{
                        justifyContent: "flex-start",
                        backgroundColor: "transparent",
                        color: action.critical
                            ? "critical.main"
                            : "text.primary",
                    }}
                >
                    {action.label}
                </Button>
            ))}
        </Box>
    </Box>
);
