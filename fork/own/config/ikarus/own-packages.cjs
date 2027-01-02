// The deb and the rpm of Ikarus stand beside those of Orca, so they take no name, menu entry, icon, script or file of theirs.
const SCRIPTS = 'resources/linux/packaging/ikarus'
// The packer names each icon after the program, which keeps its name. Two packages may not hold the same file.
const ICON_OF_ORCA = 'usr/share/icons/hicolor/*/apps/orca-ide.png'

/** Changes the settings of the packer in place. */
function ownPackages(config, name, maker) {
  config.linux.maintainer = maker
  config.linux.desktop.entry.Icon = name
  for (const [kind, file] of [
    ['deb', `${name}_\${version}_\${arch}.\${ext}`],
    ['rpm', `${name}-\${version}.\${arch}.\${ext}`]
  ]) {
    Object.assign(config[kind], {
      packageName: name,
      artifactName: file,
      afterInstall: `${SCRIPTS}/after-install.sh`,
      afterRemove: `${SCRIPTS}/after-remove.sh`,
      fpm: [...config[kind].fpm, '--exclude', ICON_OF_ORCA, `resources/icon.png=/usr/share/icons/hicolor/256x256/apps/${name}.png`]
    })
  }
  // An rpm names only its files, and the empty folders would stay after its removal.
  config.rpm.fpm.unshift('--directories', `/opt/${config.productName}`)
}

module.exports = { ownPackages }
