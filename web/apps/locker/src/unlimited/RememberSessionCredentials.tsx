import { authPageConfig } from "@/auth-page-config";
import { LockerAuthShell } from "@/components/auth/LockerAuthShell";
import { Box, Checkbox, FormControlLabel, Typography } from "@mui/material";
import {
    AuthPageProvider,
    type AuthPageConfig,
} from "ente-accounts/components/auth/AuthPageProvider";
import { haveMasterKeyInSession } from "ente-base/session-storage";
import i18n from "i18next";
import React, { useEffect, useState } from "react";
import {
    forgetRememberedSession,
    isRememberSessionEnabled,
    setRememberSessionEnabled,
} from "./remember-session";

// Own strings, so that Ente's translation files stay untouched.
const strings = () =>
    i18n.language.startsWith("de")
        ? {
              label: "Auf diesem Gerät angemeldet bleiben",
              hint: "Wer dieses Browserprofil benutzt, kommt dann ohne Passwort an deine Dokumente. Nur auf eigenen Geräten. Endet nach 30 Tagen ohne Nutzung, spätestens nach 90 Tagen, und beim Abmelden.",
          }
        : {
              label: "Stay signed in on this device",
              hint: "Anyone using this browser profile can then open your documents without the password. Only on your own devices. Ends after 30 days without use, after 90 days at the latest, and when you log out.",
          };

const RememberSessionCheckbox: React.FC = () => {
    const [checked, setChecked] = useState(isRememberSessionEnabled);
    const { label, hint } = strings();

    return (
        <Box sx={{ mt: 2 }}>
            <FormControlLabel
                label={label}
                control={
                    <Checkbox
                        checked={checked}
                        onChange={(_, value) => {
                            setChecked(value);
                            void setRememberSessionEnabled(value);
                        }}
                    />
                }
            />
            <Typography variant="small" component="p" color="text.muted">
                {hint}
            </Typography>
        </Box>
    );
};

const Shell: AuthPageConfig["Shell"] = ({ children, ...props }) => (
    <LockerAuthShell {...props}>
        {children}
        <RememberSessionCheckbox />
    </LockerAuthShell>
);

const config: AuthPageConfig = { ...authPageConfig, Shell };

// The password is about to be asked (no key in this tab, and no pending second
// factor): an older opt in is over, the box starts unchecked.
const isPasswordNeeded = () =>
    typeof window !== "undefined" &&
    !haveMasterKeyInSession() &&
    !sessionStorage.getItem("keyEncryptionKey");

/** Ente's password page with the "stay signed in" checkbox added. */
export const RememberSessionCredentials: React.FC<React.PropsWithChildren> = ({
    children,
}) => {
    const [needsReset] = useState(isPasswordNeeded);
    const [isReady, setIsReady] = useState(!needsReset);

    useEffect(() => {
        if (needsReset)
            void forgetRememberedSession().then(() => setIsReady(true));
    }, [needsReset]);

    if (!isReady) return null;

    return <AuthPageProvider value={config}>{children}</AuthPageProvider>;
};
