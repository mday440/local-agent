# Code signing setup (so Smart App Control lets Shiba10G run)

Shiba10G's GitHub build signs everything automatically (the app, the llama.cpp
engine files and the installer) as soon as the secrets below exist. Until then
it builds unsigned.

This uses **Microsoft Artifact Signing** (formerly Trusted Signing). It's billed
monthly through Azure; check the current price on the Azure pricing page.

## 1. Azure account

1. Create an Azure account at https://azure.microsoft.com and a pay-as-you-go subscription.
2. For signing as an individual, your Azure billing account's **Account Type must be
   Individual**, and its legal name and billing address must be correct. They appear
   on the certificate.

## 2. Artifact Signing resources (Azure portal)

1. **Register the provider:** Subscriptions → your subscription → Resource providers →
   find `Microsoft.CodeSigning` → Register.
2. **Create an Artifact Signing account:** search "Artifact Signing" → Create. Pick a
   resource group, a name (e.g. `shiba10g`), a region, and the **Basic** tier.
   Write down the account's **endpoint URL** (on its Overview page, e.g.
   `https://eus.codesigning.azure.net`).
3. **Give yourself the "Artifact Signing Identity Verifier" role** on the account
   (Access control (IAM) → Add role assignment) so you can do step 4.
4. **Identity validation:** in the account, Identity validations → New identity →
   **Public** → Individual. Use your name exactly as on your government ID. Wait for
   it to complete (can take days).
5. **Certificate profile:** Certificate profiles → Create → **Public Trust**.
   Name it e.g. `shiba10g-public`.

## 3. A login for GitHub to sign with

1. Microsoft Entra ID → App registrations → New registration → name `shiba10g-github`.
   Write down the **Application (client) ID** and **Directory (tenant) ID**.
2. In that app: Certificates & secrets → New client secret. Copy the **secret value**
   right away (it's shown once).
3. Back in the Artifact Signing account (or the certificate profile): Access control
   (IAM) → Add role assignment → **Artifact Signing Certificate Profile Signer** →
   assign to `shiba10g-github`.

## 4. GitHub secrets

Repo **mday440/local-agent → Settings → Secrets and variables → Actions → New repository secret**:

| Name | Value |
|---|---|
| `AZURE_CLIENT_ID` | Application (client) ID |
| `AZURE_TENANT_ID` | Directory (tenant) ID |
| `AZURE_CLIENT_SECRET` | The client secret value |
| `SIGNING_ENDPOINT` | Account endpoint URL, e.g. `https://eus.codesigning.azure.net` |
| `SIGNING_ACCOUNT` | Artifact Signing account name |
| `SIGNING_PROFILE` | Certificate profile name |

Then run the build again (Actions → Build Windows installer → Run workflow). The log
step "Set up code signing" should run instead of being skipped.

## Auto-update keys (optional, for in-app updates)

Updates are verified with a separate key pair (not the Azure certificate).

1. On any PC with Node.js: `npx @tauri-apps/cli signer generate -w shiba10g-updater.key`
   (set a password when asked). Keep the `.key` file private.
2. Add GitHub secrets:
   - `TAURI_SIGNING_PRIVATE_KEY`: the contents of `shiba10g-updater.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: the password
   - `TAURI_UPDATER_PUBKEY`: the contents of `shiba10g-updater.key.pub`
3. Publish versions by pushing a tag like `v0.5.0`. The app checks the latest release.
