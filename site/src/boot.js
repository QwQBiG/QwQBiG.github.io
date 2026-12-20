// Browser activation cannot be replayed after the WASM download completes.
// Keep the two first-tap paths alive until the Rust handlers are installed.
(() => {
  const audio = document.querySelector('#audio-player');
  audio.controls = false;
  const portrait = document.querySelector('character-portrait');
  const firstInput = event => {
    const button = event.target.closest('button');
    if (!button) return;
    if (button.id === 'play-btn') {
      if (audio.paused) audio.play().catch(() => button.setAttribute('aria-busy', 'false'));
      else audio.pause();
      button.setAttribute('aria-busy', String(!audio.paused));
    } else if (portrait.contains(button) && !portrait.dataset.ready) {
      portrait.dataset.pendingClicks = String(Number(portrait.dataset.pendingClicks || 0) + 1);
    }
  };
  document.addEventListener('click', firstInput);
  import('/pkg/home.js')
    .then(mod => mod.default())
    .then(() => document.removeEventListener('click', firstInput))
    .catch(error => {
      document.documentElement.dataset.ready = 'failed';
      console.error('Could not initialize the interactive widgets', error);
      audio.controls = true;
      document.removeEventListener('click', firstInput);
      document.getElementById('passive-mode').media = 'all';
    });
})();
