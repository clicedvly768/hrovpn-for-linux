configure_file(
  input: 'app.hirovpn.client.desktop.in',
  output: 'app.hirovpn.client.desktop',
  copy: true,
  install: true,
  install_dir: get_option('datadir') / 'applications',
)

configure_file(
  input: 'app.hirovpn.client.metainfo.xml.in',
  output: 'app.hirovpn.client.metainfo.xml',
  copy: true,
  install: true,
  install_dir: get_option('datadir') / 'metainfo',
)

install_data(
  'icons/hicolor/scalable/apps/app.hirovpn.client.svg',
  install_dir: get_option('datadir') / 'icons/hicolor/scalable/apps',
)

install_data(
  'icons/hicolor/symbolic/apps/app.hirovpn.client-symbolic.svg',
  'icons/hicolor/symbolic/apps/app.hirovpn.client-connected-symbolic.svg',
  'icons/hicolor/symbolic/apps/app.hirovpn.client-disconnected-symbolic.svg',
  install_dir: get_option('datadir') / 'icons/hicolor/symbolic/apps',
)
