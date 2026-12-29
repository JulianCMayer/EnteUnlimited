import { RememberSessionCredentials } from "@/unlimited/RememberSessionCredentials";
import CredentialsPage from "ente-accounts/pages/credentials";

export default function Credentials() {
    return (
        <RememberSessionCredentials>
            <CredentialsPage />
        </RememberSessionCredentials>
    );
}
