dry_run=false
extra=()
while (($#)); do
  case "$1" in
    --dry-run) dry_run=true; shift ;;
    -h|--help)
      echo 'Usage: nix run .#install -- [--dry-run] [-- other-app.nwa ...]'
      echo 'A real upload replaces the external app set. Include every app you want to keep.'
      exit 0 ;;
    --) shift; extra=("$@"); break ;;
    *) printf 'Unknown argument: %s\n' "$1" >&2; exit 2 ;;
  esac
done
numworks_upload "$dry_run" "$NUMWORKS_ARTIFACT" "${extra[@]}"
