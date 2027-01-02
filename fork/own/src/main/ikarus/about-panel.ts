import { createGpuAccelerationAboutPanelOptions } from '../menu/gpu-acceleration-about-panel'
import { madeOf } from '../../shared/ikarus/made-of'

export function createAboutPanelOptions(
  options: Parameters<typeof createGpuAccelerationAboutPanelOptions>[0]
): Electron.AboutPanelOptionsOptions {
  const panel = createGpuAccelerationAboutPanelOptions(options)
  return { ...panel, credits: [panel.credits, madeOf()].filter(Boolean).join('\n') }
}
