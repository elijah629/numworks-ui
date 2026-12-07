dry_run=false
replace_set=false
extra=()
while (($#)); do
  case "$1" in
    --list) [[ $# == 1 && "$dry_run$replace_set" == falsefalse ]] || exit 2; numworks_apps --list; exit $? ;;
    --replace-set) replace_set=true; shift ;;
    --dry-run) dry_run=true; shift ;;
    -h|--help)
      echo 'Usage: nix run .#install -- [--dry-run] [--replace-set] [-- other-app.nwa ...]'
      echo 'Use --list to see the set remembered on this computer. First install requires --replace-set.'
      exit 0 ;;
    --) shift; extra=("$@"); break ;;
    *) printf 'Unknown argument: %s\n' "$1" >&2; exit 2 ;;
  esac
done
numworks_upload "$dry_run" "$replace_set" "$NUMWORKS_ARTIFACT" "${extra[@]}"
