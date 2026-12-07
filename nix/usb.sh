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

numworks_apps() {
  export -f numworks_doctor
  python3 "$NUMWORKS_APP_SET" "$@"
}

numworks_upload() {
  local dry_run="$1" replace_set="$2"
  shift 2
  local -a options=()
  if [[ "$dry_run" == true ]]; then options+=(--dry-run); fi
  if [[ "$replace_set" == true ]]; then options+=(--replace-set); fi
  numworks_apps "${options[@]}" -- "$@"
}
