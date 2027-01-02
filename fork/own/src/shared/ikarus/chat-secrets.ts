import type { ProjectConfig } from '../project/project-types'

/** A chat gets the secrets of its project only when a person has switched this on. Nothing saved means off. */
export type ChatSecretsSetting = { chatProjectSecrets?: boolean }

export function chatsGetSecrets(settings: object | null | undefined): boolean {
  return !!settings && 'chatProjectSecrets' in settings && settings.chatProjectSecrets === true
}

/** The project as a chat may see it. Its plain variables stay. */
export function projectForChat<T extends { config?: ProjectConfig }>(project: T, settings: object | null | undefined): T {
  return chatsGetSecrets(settings) ? project : { ...project, config: { ...project.config, secretDeclarations: [] } }
}
