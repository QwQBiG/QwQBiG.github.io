import site from './tailwind.config.mjs';

export default {
  ...site,
  theme: {
    ...site.theme,
    extend: { ...site.theme.extend, screens: { desktop: '924px' } },
  },
  // Only these templates and handlers supply utility classes to the homepage.
  content: [
    './src/pages/index.astro',
    './src/components/CharacterPortrait.astro',
    './src/components/ui/{GlassCard,HoverTilt}.astro',
    './src/components/widgets/{CalendarWidget,ClockWidget,MusicWidget}.astro',
    './src/scripts/home-interactions.js',
  ],
};
