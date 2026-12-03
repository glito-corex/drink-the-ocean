[Reading 55 lines from start (total: 55 lines, 0 remaining)]

(() => {
  const windowElement = document.querySelector('.loader-window');
  const statusTitle = document.getElementById('status-title');
  const statusDescription = document.getElementById('status-description');
  const progressLabel = document.getElementById('progress-label');
  const progressNumber = document.getElementById('progress-number');
  const progressFill = document.getElementById('progress-fill');
  const progressTrack = document.getElementById('progress-track');
  const progressFraction = document.getElementById('progress-fraction');
  const statusDetail = document.getElementById('status-detail');

  function setProgress(value) {
    const progress = Math.max(0, Math.min(100, Number(value) || 0));
    progressFill.style.width = progress + '%';
    progressNumber.innerHTML = Math.round(progress) + '<span>%</span>';
    progressFraction.textContent = Math.round(progress) + ' / 100';
    progressTrack.setAttribute('aria-valuenow', String(Math.round(progress)));
  }

  // Interface publique à appeler depuis le processus principal / le bridge de l'application.
  // Aucun décompactage, accès au fichier .7z ou lancement du jeu n'est effectué ici.
  window.GameLoaderUI = {
    setProgress,
    setStatus({ phase, title, description, detail, progressLabel: label } = {}) {
      if (title !== undefined && statusTitle) statusTitle.textContent = title;
      if (description !== undefined) statusDescription.textContent = description;
      if (detail !== undefined) statusDetail.textContent = detail;
      if (label !== undefined) progressLabel.textContent = label;
      windowElement.classList.remove('is-error', 'is-ready');
    },
    setError(message = 'Une erreur est survenue pendant le démarrage.') {
      windowElement.classList.remove('is-ready');
      windowElement.classList.add('is-error');
      if (statusTitle) statusTitle.textContent = 'Impossible de lancer le jeu';
      statusDescription.textContent = message;
      statusDetail.textContent = 'Une intervention est nécessaire';
      progressLabel.textContent = 'ERREUR';
    },
    setReady(message = 'Le jeu est prêt.') {
      setProgress(100);
      windowElement.classList.remove('is-error');
      windowElement.classList.add('is-ready');
      if (statusTitle) statusTitle.textContent = 'Lancement du jeu';
      statusDescription.textContent = message;
      statusDetail.textContent = 'Préparation terminée';
      progressLabel.textContent = 'TERMINÉ';
      const sp = document.getElementById('spinner'); if (sp) sp.style.animation = 'none';
    }
  };
})();

[executed on device: DESKTOP-BT0KQIG (7e30ba08-e389-4c86-88a3-b2794f173b96)]