# sign <app or disk image…>: signs with the certificate of certificate.sh, so macOS keeps the permissions between versions.
# Without it each build counts as another app.
sign() {
    local keychain="$HOME/Library/Keychains/bruh-firma.keychain-db" secret
    if [[ -e "$keychain" ]] && secret=$(security find-generic-password -s pe.corx.Bruh.firma -a bruh -w 2>/dev/null); then
        security unlock-keychain -p "$secret" "$keychain"
        codesign --force --sign "Bruh Local" --keychain "$keychain" "$@"
    else
        echo "No \"Bruh Local\" certificate: macOS will ask for the permissions again." >&2
        codesign --force --sign - "$@"
    fi
}
