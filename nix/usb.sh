numworks_doctor() {
  node - "$NUMWORKS_NWLINK" <<'JS'
const {usb} = require(process.argv[2] + '/usb');
const devices = usb.getDeviceList().filter(({deviceDescriptor: {idVendor, idProduct}}) =>
  idVendor === 0x0483 && idProduct === 0xa291
);
if (devices.length !== 1) {
  console.error(`Found ${devices.length} NumWorks calculators. Connect exactly one with a data cable, power it on, and accept its USB prompt.`);
  process.exit(1);
}
try {
  devices[0].open();
  devices[0].close();
  console.log('NumWorks USB access ready.');
} catch (error) {
  console.error(`USB access failed: ${error.message}. On NixOS, enable nixosModules.numworks-usb and reconnect.`);
  process.exit(1);
}
JS
}

numworks_validate() {
  local app
  for app in "$@"; do
    if [[ ! -f "$app" || "$app" != *.nwa ]]; then
      printf 'Not an NWA file: %s\n' "$app" >&2
      return 2
    fi
  done
}

numworks_check_link() (
  local scratch app
  scratch=$(mktemp -d) || return
  trap 'rm -rf -- "$scratch"' EXIT
  for app in "$@"; do
    case "$app" in
      /*) ;;
      *) app="./$app" ;;
    esac
    rm -f -- "$scratch/app.bin"
    if ! nwlink nwa-bin "$app" "$scratch/app.bin" || [[ ! -s "$scratch/app.bin" ]]; then
      printf 'Could not link %s. No apps were installed.\n' "$app" >&2
      return 1
    fi
  done
)

numworks_upload() {
  local dry_run="$1"
  shift
  numworks_validate "$@" || return
  numworks_check_link "$@" || return
  printf 'External app set (%s files):\n' "$#"
  printf '  %s\n' "$@"
  if [[ "$dry_run" == true ]]; then
    echo 'Dry run: no USB access and no changes to the calculator.'
    return 0
  fi
  echo 'Replacing the external app set; apps not listed will be removed.'
  numworks_doctor || return
  # The primary artifact is a store path. Prefix relative extras so nwlink never
  # interprets a filename starting with a dash as a CLI option.
  local app
  local -a paths=()
  for app in "$@"; do
    case "$app" in
      /*) paths+=("$app") ;;
      *) paths+=("./$app") ;;
    esac
  done
  nwlink install-nwa "${paths[@]}"
}
