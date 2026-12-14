// Installed builds only. Electron handles the native close confirmation.
window.addEventListener('beforeunload', event => {
  const game = document.querySelector('#game');
  if(game?.dataset.hero && (game.dataset.saved === 'false' || game.getAttribute('aria-busy') === 'true')){
    event.preventDefault();
    event.returnValue = false;
  }
});
