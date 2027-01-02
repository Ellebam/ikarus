// Keeps the entry out of the app with which it would look for a computer of a developer in the network.
// Expo writes it for its own tools and takes it out again in a step of the build that does not say what it waits for, so it may run too early.
const { withInfoPlist } = require('expo/config-plugins')

module.exports = (config) =>
  withInfoPlist(config, (one) => {
    const left = (one.modResults.NSBonjourServices ?? []).filter((service) => !service.startsWith('_expo.'))
    if (left.length) one.modResults.NSBonjourServices = left
    else delete one.modResults.NSBonjourServices
    return one
  })
