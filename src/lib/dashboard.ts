export const dashboardKeys = {
  columns: 'moddeck.dashboard.columns.v1',
  shortcuts: 'moddeck.dashboard.shortcuts.v1',
} as const;

export const destinations = [
  { id: 'nexus', label: 'Open on Nexus', short: 'Nexus' },
  { id: 'posts', label: 'Posts', short: 'Posts' },
  { id: 'bugs', label: 'Bug inbox', short: 'Bugs' },
  { id: 'stats', label: 'Analytics', short: 'Stats' },
  { id: 'projects', label: 'Projects & Tasks', short: 'Tasks' },
  { id: 'editor', label: 'Edit description', short: 'Edit text' },
  { id: 'release', label: 'Prepare release', short: 'Release' },
  { id: 'editWeb', label: 'Edit on Nexus', short: 'Nexus edit' },
] as const;

export const modActions = [
  ...destinations,
  { id: 'seen', label: 'Mark comments seen', short: 'Mark seen' },
  { id: 'pin', label: 'Pin', short: 'Pin' },
  { id: 'hide', label: 'Hide', short: 'Hide' },
  { id: 'up', label: 'Move up', short: 'Up' },
  { id: 'down', label: 'Move down', short: 'Down' },
] as const;

export type ModAction = (typeof modActions)[number];
export type Shortcuts = {
  destination: (typeof destinations)[number]['id'];
  buttons: ModAction['id'][];
};

export const defaultShortcuts: Shortcuts = { destination: 'nexus', buttons: ['posts', 'bugs', 'editor'] };

export function loadShortcuts(): Shortcuts {
  try {
    const saved = JSON.parse(localStorage.getItem(dashboardKeys.shortcuts) ?? 'null');
    return {
      destination:
        destinations.find((item) => item.id === saved?.destination)?.id ?? defaultShortcuts.destination,
      buttons: Array.isArray(saved?.buttons)
        ? modActions.filter((item) => saved.buttons.includes(item.id)).map((item) => item.id)
        : defaultShortcuts.buttons,
    };
  } catch {
    return defaultShortcuts;
  }
}
