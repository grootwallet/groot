import type { Locale } from './i18n';
import type { MessageValues, Translation, CatalogSection } from './locales/types';
import { settingsCopy, localCoreErrorCopy } from './locales/settings';
import { onboardingCopy } from './locales/onboarding';
import { componentCopy } from './locales/components';
import { walletCopy } from './locales/wallet';
import { sendCopy, spendPolicyCopy, signerRoleCopy } from './locales/send';
import { hardwareCopy } from './locales/hardware';
import { multisigCopy } from './locales/multisig';
import { accessibilityCopy } from './locales/accessibility';
import { attributeCopy } from './locales/attributes';
import { dynamicCopy } from './locales/dynamic';
import { coordinationCopy } from './locales/coordination';

export type { MessageValues, Translation, CatalogSection } from './locales/types';

// English source copy is the stable catalog key. Keeping the source beside both
// translations makes reviews able to compare meaning without chasing opaque IDs.
// User data and protocol identifiers must never be passed through this catalog.
export const copyCatalog = {
  'What’s new': { fr: 'Nouveautés', es: 'Novedades' },
  Updates: { fr: 'Mises à jour', es: 'Actualizaciones' },
  'New update available': {
    fr: 'Nouvelle mise à jour disponible',
    es: 'Nueva actualización disponible'
  },
  'Check for updates': { fr: 'Rechercher une mise à jour', es: 'Buscar actualizaciones' },
  'Check automatically once a day': {
    fr: 'Rechercher automatiquement une fois par jour',
    es: 'Buscar automáticamente una vez al día'
  },
  'Checks contact GitHub and disclose your IP address and Groot version, never wallet data. Installation stays under your control.':
    {
      fr: 'Les recherches contactent GitHub et révèlent votre adresse IP et la version de Groot, jamais les données du portefeuille. Vous contrôlez l’installation.',
      es: 'Las búsquedas contactan con GitHub y revelan tu dirección IP y versión de Groot, nunca datos del monedero. Tú controlas la instalación.'
    },
  'Checking for updates…': { fr: 'Recherche de mise à jour…', es: 'Buscando actualizaciones…' },
  'You are up to date.': { fr: 'Votre version est à jour.', es: 'Tu versión está actualizada.' },
  'Downloading and verifying…': {
    fr: 'Téléchargement et vérification…',
    es: 'Descargando y verificando…'
  },
  'Download verified installer': {
    fr: 'Télécharger le programme vérifié',
    es: 'Descargar el instalador verificado'
  },
  'Reveal installer': { fr: 'Afficher le programme d’installation', es: 'Mostrar el instalador' },
  'Installer verified': { fr: 'Programme d’installation vérifié', es: 'Instalador verificado' },
  'Installer verified. Reveal it to install when you are ready.': {
    fr: 'Programme d’installation vérifié. Affichez-le pour l’installer quand vous serez prêt.',
    es: 'Instalador verificado. Muéstralo para instalarlo cuando quieras.'
  },
  'Verified downloads are unavailable until the owner’s key and signed release assets are configured.':
    {
      fr: 'Les téléchargements vérifiés seront disponibles après configuration de la clé du propriétaire et des fichiers de version signés.',
      es: 'Las descargas verificadas estarán disponibles cuando se configuren la clave del propietario y los archivos firmados.'
    },
  'Could not reach GitHub. Check your connection and retry.': {
    fr: 'GitHub est inaccessible. Vérifiez votre connexion et réessayez.',
    es: 'No se pudo contactar con GitHub. Comprueba tu conexión y reintenta.'
  },
  'GitHub is limiting requests. Try again in an hour.': {
    fr: 'GitHub limite les requêtes. Réessayez dans une heure.',
    es: 'GitHub limita las solicitudes. Reintenta dentro de una hora.'
  },
  'This release does not have a supported installer and signed manifest.': {
    fr: 'Cette version ne possède pas de programme compatible accompagné d’un manifeste signé.',
    es: 'Esta versión no tiene un instalador compatible con manifiesto firmado.'
  },
  'Update downloads are unavailable on this platform.': {
    fr: 'Les téléchargements de mise à jour sont indisponibles sur cette plateforme.',
    es: 'Las descargas de actualizaciones no están disponibles en esta plataforma.'
  },
  'The release verification key is not configured. No installer was downloaded.': {
    fr: 'La clé de vérification n’est pas configurée. Aucun programme n’a été téléchargé.',
    es: 'La clave de verificación no está configurada. No se descargó ningún instalador.'
  },
  'Installer verification failed. The download was discarded.': {
    fr: 'La vérification a échoué. Le téléchargement a été supprimé.',
    es: 'La verificación falló. Se eliminó la descarga.'
  },
  'Update cancelled.': { fr: 'Mise à jour annulée.', es: 'Actualización cancelada.' },
  'An update operation is already running.': {
    fr: 'Une opération de mise à jour est en cours.',
    es: 'Ya hay una operación de actualización en curso.'
  },
  'Could not save or reveal the installer. Check local file access and retry.': {
    fr: 'Impossible d’enregistrer ou d’afficher le programme. Vérifiez l’accès aux fichiers et réessayez.',
    es: 'No se pudo guardar o mostrar el instalador. Comprueba el acceso a archivos y reintenta.'
  },
  'Could not save the app preference. Try again.': {
    fr: 'Impossible d’enregistrer la préférence. Réessayez.',
    es: 'No se pudo guardar la preferencia. Reintenta.'
  },
  'Update check failed': {
    fr: 'Recherche de mise à jour échouée',
    es: 'Falló la búsqueda de actualizaciones'
  },
  'Update download failed': {
    fr: 'Téléchargement de mise à jour échoué',
    es: 'Falló la descarga de actualización'
  },
  'Groot v{version}': { fr: 'Groot v{version}', es: 'Groot v{version}' },
  'Maintenance work makes wallet screens, restart recovery and device operations more predictable.':
    {
      fr: 'Les travaux de maintenance rendent les écrans, la reprise après redémarrage et les opérations avec les appareils plus prévisibles.',
      es: 'El mantenimiento hace más predecibles las pantallas, la recuperación tras reiniciar y las operaciones con dispositivos.'
    },
  'Windows and Ubuntu Testnet4 builds now bundle the verified fast HWI runtime for physical testing.':
    {
      fr: 'Les versions Testnet4 pour Windows et Ubuntu intègrent désormais le moteur HWI rapide vérifié pour les tests physiques.',
      es: 'Las versiones Testnet4 para Windows y Ubuntu ahora incluyen el entorno HWI rápido verificado para pruebas físicas.'
    },
  'Version numbering returns to the pre-1.0 line with the 0.5.4 candidate.': {
    fr: 'La numérotation revient à la série antérieure à 1.0 avec la version candidate 0.5.4.',
    es: 'La numeración vuelve a la serie anterior a 1.0 con la versión candidata 0.5.4.'
  },
  'Seven hardware signers now connect, identify, verify addresses and sign much faster.': {
    fr: 'Sept appareils de signature matériels se connectent, s’identifient, vérifient les adresses et signent beaucoup plus vite.',
    es: 'Siete dispositivos de firma se conectan, se identifican, verifican direcciones y firman mucho más rápido.'
  },
  'A simpler start page helps you create, connect or recover a wallet.': {
    fr: 'Une page d’accueil plus simple vous aide à créer, connecter ou restaurer un portefeuille.',
    es: 'Una página de inicio más sencilla te ayuda a crear, conectar o recuperar un monedero.'
  },
  'Mainnet payments no longer have a 0.01 BTC app limit; transaction and fee checks still apply.': {
    fr: 'Sur Mainnet, les paiements ne sont plus limités à 0,01 BTC par l’application ; les contrôles des transactions et des frais restent en place.',
    es: 'En Mainnet, los pagos ya no tienen el límite de 0,01 BTC de la aplicación; siguen las comprobaciones de transacciones y comisiones.'
  },
  'Wallet scans show progress sooner, with clearer activity, errors and payment results.': {
    fr: 'Les analyses de portefeuille affichent leur progression plus tôt, avec une activité, des erreurs et des résultats de paiement plus clairs.',
    es: 'Los análisis del monedero muestran antes su progreso, con actividad, errores y resultados de pago más claros.'
  },
  'Testnet4 preview: pair an iPhone key and sign multisig transactions by QR; unavailable on Mainnet.':
    {
      fr: 'Aperçu Testnet4 : associez une clé iPhone et signez des transactions multisig par QR ; indisponible sur Mainnet.',
      es: 'Vista previa de Testnet4: vincula una clave de iPhone y firma transacciones multifirma por QR; no disponible en Mainnet.'
    },
  'Test-network preview: Partner and Family Continuity wallets with Miniscript recovery paths; unavailable on Mainnet.':
    {
      fr: 'Aperçu sur les réseaux de test : portefeuilles Continuité Partenaire et Famille avec voies de récupération Miniscript ; indisponibles sur Mainnet.',
      es: 'Vista previa en redes de prueba: monederos de Continuidad de Pareja y Familia con rutas de recuperación Miniscript; no disponibles en Mainnet.'
    },
  'Testnet4 iPhone development UI; mobile key creation, recovery, signing and broadcast remain unavailable.':
    {
      fr: 'Interface iPhone de développement Testnet4 ; création de clés, restauration, signature et diffusion mobiles restent indisponibles.',
      es: 'Interfaz de desarrollo Testnet4 para iPhone; la creación de claves, recuperación, firma y difusión móviles siguen sin estar disponibles.'
    },
  'Approve the first wallet-history scan or connect your own node, with clearer retry controls.': {
    fr: 'Autorisez la première analyse de l’historique ou connectez votre propre nœud, avec des contrôles de reprise plus clairs.',
    es: 'Autoriza el primer análisis del historial o conecta tu propio nodo, con controles de reintento más claros.'
  },
  'Restore standard multisig backups and their address labels more reliably; inspect one receive/change descriptor.':
    {
      fr: 'Restaurez plus fiablement les sauvegardes multisig standard et leurs libellés ; consultez un descripteur unique de réception et de monnaie.',
      es: 'Restaura con más fiabilidad copias multisig estándar y sus etiquetas; consulta un descriptor único de recepción y cambio.'
    },
  'Change the app PIN for hardware and multisig wallets. Your software-wallet passphrase stays fixed.':
    {
      fr: 'Modifiez le PIN de l’application pour les portefeuilles matériels et multisig. La phrase secrète du portefeuille logiciel reste fixe.',
      es: 'Cambia el PIN de la aplicación para monederos con dispositivos y multisig. La frase de contraseña del monedero de software permanece fija.'
    },
  'Clearer hardware identity and policy-address details, permanent-label entry and wallet deletion safeguards.':
    {
      fr: 'Identification des appareils, détails des adresses de politique, saisie des libellés permanents et protections de suppression plus clairs.',
      es: 'Identidad de dispositivos, detalles de direcciones de política, introducción de etiquetas permanentes y protecciones de eliminación más claros.'
    },
  'Optional update checks, verified installer preparation and offline release notes; current guides consolidated.':
    {
      fr: 'Recherche facultative de mises à jour, préparation de programmes vérifiés et notes hors ligne ; guides actuels consolidés.',
      es: 'Búsqueda opcional de actualizaciones, preparación de instaladores verificados y notas sin conexión; guías actuales consolidadas.'
    },

  '{count} coin settings changed.': {
    fr: '{count} réglages de pièces modifiés.',
    es: '{count} ajustes de monedas cambiados.'
  },
  '{count} signer keys matched; current signer names kept.': {
    fr: '{count} clés de signataires reconnues ; noms actuels conservés.',
    es: '{count} claves de firmantes coinciden; se mantienen los nombres actuales.'
  },
  '{count} unsupported records skipped.': {
    fr: '{count} entrées non prises en charge ignorées.',
    es: '{count} registros no compatibles omitidos.'
  },
  'A smaller signer group can recover the wallet after a delay.': {
    fr: 'Un groupe réduit de signataires peut récupérer le portefeuille après un délai.',
    es: 'Un grupo menor de firmantes puede recuperar el monedero tras un plazo.'
  },
  'Address could not be created': {
    fr: 'Impossible de créer l’adresse',
    es: 'No se pudo crear la dirección'
  },
  'App PIN changed': { fr: 'PIN de l’application modifié', es: 'PIN de la aplicación cambiado' },
  'App PIN not changed': {
    fr: 'PIN de l’application non modifié',
    es: 'PIN de la aplicación sin cambiar'
  },
  'Approve the history scan to restore transaction history.': {
    fr: 'Approuvez l’analyse pour restaurer l’historique des transactions.',
    es: 'Aprueba el escaneo para restaurar el historial de transacciones.'
  },
  'Change app PIN': { fr: 'Changer le PIN de l’application', es: 'Cambiar PIN de la aplicación' },
  'Changing PIN…': { fr: 'Modification du PIN…', es: 'Cambiando PIN…' },
  'Confirm new app PIN': { fr: 'Confirmer le nouveau PIN', es: 'Confirmar nuevo PIN' },
  'Current app PIN': { fr: 'PIN actuel de l’application', es: 'PIN actual de la aplicación' },
  'Checking wallet privacy…': {
    fr: 'Vérification de la confidentialité du portefeuille…',
    es: 'Comprobando la privacidad del monedero…'
  },
  'Groot is checking which network will receive your wallet history.': {
    fr: 'Groot vérifie quel réseau recevra l’historique de votre portefeuille.',
    es: 'Groot está comprobando qué red recibirá el historial de tu monedero.'
  },
  'Could not check wallet privacy': {
    fr: 'Impossible de vérifier la confidentialité du portefeuille',
    es: 'No se pudo comprobar la privacidad del monedero'
  },
  'Groot could not verify which network would receive your wallet history. Try again before approving.':
    {
      fr: 'Groot n’a pas pu vérifier quel réseau recevrait l’historique de votre portefeuille. Réessayez avant d’autoriser.',
      es: 'Groot no pudo comprobar qué red recibiría el historial de tu monedero. Inténtalo de nuevo antes de autorizar.'
    },
  'Groot’s network can see your wallet activity. Your keys stay on your device.': {
    fr: 'Le réseau Groot peut voir l’activité de votre portefeuille. Vos clés restent sur votre appareil.',
    es: 'La red de Groot puede ver la actividad de tu monedero. Tus claves permanecen en tu dispositivo.'
  },
  'Imported {imported}; {unchanged} already present.': {
    fr: '{imported} importées ; {unchanged} déjà présentes.',
    es: '{imported} importadas; {unchanged} ya presentes.'
  },
  'Locks this wallet after changing its PIN.': {
    fr: 'Verrouille ce portefeuille après le changement de PIN.',
    es: 'Bloquea este monedero después de cambiar su PIN.'
  },
  'Open Policy, verify the required signers, then return here.': {
    fr: 'Ouvrez Politique, vérifiez les signataires requis, puis revenez ici.',
    es: 'Abre Política, verifica los firmantes necesarios y vuelve aquí.'
  },
  'Scan could not start': {
    fr: 'Impossible de lancer l’analyse',
    es: 'No se pudo iniciar el escaneo'
  },
  'Set up my own node': { fr: 'Configurer mon propre nœud', es: 'Configurar mi propio nodo' },
  'Unlock this wallet with your new PIN.': {
    fr: 'Déverrouillez ce portefeuille avec votre nouveau PIN.',
    es: 'Desbloquea este monedero con tu nuevo PIN.'
  },
  'Use Groot’s network for simplicity and speed, or set up your own node for better privacy.': {
    fr: 'Utilisez le réseau Groot pour sa simplicité et sa rapidité, ou votre propre nœud pour plus de confidentialité.',
    es: 'Usa la red de Groot por su sencillez y rapidez, o configura tu propio nodo para más privacidad.'
  },
  'Verify this wallet on your hardware signers before receiving bitcoin.': {
    fr: 'Vérifiez ce portefeuille sur vos signataires matériels avant de recevoir du bitcoin.',
    es: 'Verifica este monedero en tus firmantes físicos antes de recibir bitcoin.'
  },
  'Verify your wallet policy': {
    fr: 'Vérifier la politique du portefeuille',
    es: 'Verificar la política del monedero'
  },
  'Your hardware keys and device passphrase stay the same. This wallet will lock after the change.':
    {
      fr: 'Vos clés matérielles et la passphrase de l’appareil restent inchangées. Ce portefeuille sera verrouillé après le changement.',
      es: 'Tus claves físicas y la frase de contraseña del dispositivo no cambian. Este monedero se bloqueará tras el cambio.'
    },
  'Your own node checks your wallet history. Your keys stay on your device.': {
    fr: 'Votre propre nœud vérifie l’historique du portefeuille. Vos clés restent sur votre appareil.',
    es: 'Tu propio nodo comprueba el historial de tu monedero. Tus claves permanecen en tu dispositivo.'
  },
  'Enlarge wallet descriptor QR': {
    fr: 'Agrandir le QR du descripteur du portefeuille',
    es: 'Ampliar el QR del descriptor del monedero'
  },
  '{count} of {total} signers identified': {
    fr: '{count} signataires identifiés sur {total}',
    es: '{count} de {total} firmantes identificados'
  },
  'A software wallet with bitcoin cannot be deleted until its recovery backup is verified in Groot. An empty wallet can be deleted.':
    {
      fr: 'Un portefeuille logiciel contenant du bitcoin ne peut être supprimé avant la vérification de sa sauvegarde dans Groot. Un portefeuille vide peut être supprimé.',
      es: 'Un monedero de software con bitcoin no se puede eliminar hasta verificar su copia de recuperación en Groot. Un monedero vacío se puede eliminar.'
    },
  'Approve and scan': { fr: 'Approuver et analyser', es: 'Aprobar y escanear' },
  'Approve wallet-history scan': {
    fr: 'Approuver l’analyse de l’historique',
    es: 'Aprobar el escaneo del historial'
  },
  'Choose the same standard or hidden wallet used in your backup.': {
    fr: 'Choisissez le même portefeuille standard ou caché que dans votre sauvegarde.',
    es: 'Elige el mismo monedero estándar u oculto de tu copia de seguridad.'
  },
  'Could not identify signer': {
    fr: 'Impossible d’identifier le signataire',
    es: 'No se pudo identificar al firmante'
  },
  'Could not scan hardware signers': {
    fr: 'Impossible de rechercher les signataires matériels',
    es: 'No se pudieron buscar los firmantes físicos'
  },
  'Follow your hardware signer': {
    fr: 'Suivez les instructions de votre signataire',
    es: 'Sigue las instrucciones de tu firmante físico'
  },
  'For a hidden wallet, select it on the device and scan again.': {
    fr: 'Pour un portefeuille caché, sélectionnez-le sur l’appareil puis relancez la recherche.',
    es: 'Para un monedero oculto, selecciónalo en el dispositivo y vuelve a buscar.'
  },
  'Groot managed will receive your public wallet scripts and can link your wallet activity with your connection. Your keys stay on your device. Choose Settings to use your own node.':
    {
      fr: 'Le service Groot recevra les scripts publics de votre portefeuille et pourra relier votre activité à votre connexion. Vos clés restent sur votre appareil. Ouvrez les paramètres pour utiliser votre propre nœud.',
      es: 'El servicio de Groot recibirá los scripts públicos de tu monedero y podrá vincular tu actividad con tu conexión. Tus claves permanecen en tu dispositivo. Abre Ajustes para usar tu propio nodo.'
    },
  'Groot will scan from genesis so earlier payments are not missed.': {
    fr: 'Groot analysera depuis le bloc de genèse pour retrouver les paiements antérieurs.',
    es: 'Groot escaneará desde el bloque génesis para encontrar los pagos anteriores.'
  },
  'I have backed up my recovery words.': {
    fr: 'J’ai sauvegardé mes mots de récupération.',
    es: 'He guardado mis palabras de recuperación.'
  },
  'I have backed up my signer keys and wallet descriptor.': {
    fr: 'J’ai sauvegardé les clés de mes signataires et le descripteur du portefeuille.',
    es: 'He guardado las claves de mis firmantes y el descriptor del monedero.'
  },
  'I have backed up my wallet passphrase separately.': {
    fr: 'J’ai sauvegardé séparément la phrase secrète de mon portefeuille.',
    es: 'He guardado por separado la frase de contraseña de mi monedero.'
  },
  'Identify backup signers': {
    fr: 'Identifier les signataires de la sauvegarde',
    es: 'Identificar los firmantes de la copia'
  },
  'Invalid backup': { fr: 'Sauvegarde invalide', es: 'Copia de seguridad no válida' },
  'Keep the signer connected and review its screen.': {
    fr: 'Gardez le signataire connecté et vérifiez son écran.',
    es: 'Mantén el firmante conectado y revisa su pantalla.'
  },
  'Keep your signer keys and wallet descriptor backed up.': {
    fr: 'Conservez une sauvegarde des clés et du descripteur du portefeuille.',
    es: 'Guarda las claves de tus firmantes y el descriptor del monedero.'
  },
  'Large QR code for the wallet descriptor': {
    fr: 'Grand code QR du descripteur du portefeuille',
    es: 'Código QR ampliado del descriptor del monedero'
  },
  'No, open Settings': { fr: 'Non, ouvrir les paramètres', es: 'No, abrir Ajustes' },
  'Not available yet. This policy has not been tested.': {
    fr: 'Pas encore disponible. Cette politique n’a pas été testée.',
    es: 'Aún no disponible. Esta política no se ha probado.'
  },
  'Recovery failed': { fr: 'Échec de la récupération', es: 'La recuperación falló' },
  'Scan devices': { fr: 'Rechercher les appareils', es: 'Buscar dispositivos' },
  'Scan the complete wallet history, or choose a private connection in Settings.': {
    fr: 'Analysez tout l’historique du portefeuille ou choisissez une connexion privée dans les paramètres.',
    es: 'Escanea todo el historial del monedero o elige una conexión privada en Ajustes.'
  },
  'Select each hardware signer to prove its public account key matches the backup. Groot keeps the saved policy unchanged.':
    {
      fr: 'Sélectionnez chaque signataire matériel pour vérifier que sa clé publique de compte correspond à la sauvegarde. Groot conserve la politique sauvegardée.',
      es: 'Selecciona cada firmante físico para comprobar que su clave pública de cuenta coincide con la copia. Groot conserva la política guardada.'
    },
  'The wallet descriptor could not be combined. Your saved backup is unchanged.': {
    fr: 'Impossible de combiner le descripteur du portefeuille. Votre sauvegarde reste inchangée.',
    es: 'No se pudo combinar el descriptor del monedero. Tu copia guardada permanece intacta.'
  },
  'Wallet descriptor': { fr: 'Descripteur du portefeuille', es: 'Descriptor del monedero' },
  'Wallet descriptor QR': {
    fr: 'QR du descripteur du portefeuille',
    es: 'QR del descriptor del monedero'
  },
  'Wallet descriptor QR code': {
    fr: 'Code QR du descripteur du portefeuille',
    es: 'Código QR del descriptor del monedero'
  },
  'Wallet privacy': { fr: 'Confidentialité du portefeuille', es: 'Privacidad del monedero' },
  'Your configured node will receive wallet queries. Your keys stay on your device. Choose Settings to review the connection and protect your privacy.':
    {
      fr: 'Votre nœud configuré recevra les requêtes du portefeuille. Vos clés restent sur votre appareil. Ouvrez les paramètres pour vérifier la connexion et protéger votre confidentialité.',
      es: 'Tu nodo configurado recibirá consultas del monedero. Tus claves permanecen en tu dispositivo. Abre Ajustes para revisar la conexión y proteger tu privacidad.'
    },

  'Block time': { fr: 'Heure du bloc', es: 'Hora del bloque' },
  'Block timestamp': { fr: 'Horodatage du bloc', es: 'Marca de tiempo del bloque' },
  'First seen': { fr: 'Première observation', es: 'Primera detección' },
  identify: { fr: 'identifier', es: 'identificar' },
  'Identifying signer': { fr: 'Identification du signataire', es: 'Identificando al firmante' },
  'Signer identification failed': {
    fr: 'Échec de l’identification du signataire',
    es: 'No se pudo identificar al firmante'
  },
  'Signer identified': { fr: 'Signataire identifié', es: 'Firmante identificado' },
  '{signer} is ready.': { fr: '{signer} est prêt.', es: '{signer} está listo.' },
  'Unlock or approve the public-key request on the selected device.': {
    fr: 'Déverrouillez ou approuvez la demande de clé publique sur l’appareil sélectionné.',
    es: 'Desbloquea o aprueba la solicitud de clave pública en el dispositivo seleccionado.'
  },
  'Waiting for signer identity': {
    fr: 'En attente de l’identité du signataire',
    es: 'Esperando la identidad del firmante'
  },
  'Previously verified by': { fr: 'Déjà vérifié par', es: 'Verificado anteriormente por' },
  'Connected signer identity is checked again each time.': {
    fr: 'L’identité du signataire connecté est vérifiée à chaque fois.',
    es: 'La identidad del firmante conectado se comprueba cada vez.'
  },
  'Other options': { fr: 'Autres options', es: 'Otras opciones' },
  ...settingsCopy,
  ...onboardingCopy,
  ...componentCopy,
  ...walletCopy,
  ...sendCopy,
  ...hardwareCopy,
  ...multisigCopy,
  ...accessibilityCopy,
  ...attributeCopy,
  ...dynamicCopy,
  ...coordinationCopy,
  Dismiss: { fr: 'Fermer', es: 'Cerrar' },
  Cancel: { fr: 'Annuler', es: 'Cancelar' },
  Back: { fr: 'Retour', es: 'Atrás' },
  Continue: { fr: 'Continuer', es: 'Continuar' },
  Close: { fr: 'Fermer', es: 'Cerrar' },
  Done: { fr: 'Terminé', es: 'Listo' },
  Save: { fr: 'Enregistrer', es: 'Guardar' },
  Delete: { fr: 'Supprimer', es: 'Eliminar' },
  Copy: { fr: 'Copier', es: 'Copiar' },
  Copied: { fr: 'Copié', es: 'Copiado' },
  'Try again': { fr: 'Réessayer', es: 'Intentar de nuevo' },
  'Loading…': { fr: 'Chargement…', es: 'Cargando…' },
  'Learn more': { fr: 'En savoir plus', es: 'Más información' },
  'View more details': { fr: 'Afficher plus de détails', es: 'Ver más detalles' },
  Unknown: { fr: 'Inconnu', es: 'Desconocido' },
  Unavailable: { fr: 'Indisponible', es: 'No disponible' },
  'Not available': { fr: 'Non disponible', es: 'No disponible' },
  Yes: { fr: 'Oui', es: 'Sí' },
  No: { fr: 'Non', es: 'No' },
  'Address copied': { fr: 'Adresse copiée', es: 'Dirección copiada' },
  'Address discarded': { fr: 'Adresse écartée', es: 'Dirección descartada' },
  'Address ready and copied': { fr: 'Adresse prête et copiée', es: 'Dirección lista y copiada' },
  'Address verified': { fr: 'Adresse vérifiée', es: 'Dirección verificada' },
  'Automatic lock updated': {
    fr: 'Verrouillage automatique mis à jour',
    es: 'Bloqueo automático actualizado'
  },
  'Backup file ready': {
    fr: 'Fichier de sauvegarde prêt',
    es: 'Archivo de copia de seguridad listo'
  },
  'Backup copied': { fr: 'Sauvegarde copiée', es: 'Copia de seguridad copiada' },
  'Backup not saved': { fr: 'Sauvegarde non enregistrée', es: 'Copia de seguridad no guardada' },
  'Backup saved': { fr: 'Sauvegarde enregistrée', es: 'Copia de seguridad guardada' },
  'Backup still unverified': {
    fr: 'Sauvegarde toujours non vérifiée',
    es: 'Copia de seguridad aún sin verificar'
  },
  'Balance and transactions refreshed.': {
    fr: 'Solde et transactions actualisés.',
    es: 'Saldo y transacciones actualizados.'
  },
  'Bitcoin node connected': { fr: 'Nœud Bitcoin connecté', es: 'Nodo de Bitcoin conectado' },
  'Bitcoin received': { fr: 'Bitcoin reçu', es: 'Bitcoin recibido' },
  'Coldcard policy not saved': {
    fr: 'Politique Coldcard non enregistrée',
    es: 'Política de Coldcard no guardada'
  },
  'Coldcard policy recorded': {
    fr: 'Politique Coldcard consignée',
    es: 'Política de Coldcard registrada'
  },
  'Coldcard policy saved': {
    fr: 'Politique Coldcard enregistrée',
    es: 'Política de Coldcard guardada'
  },
  'Continue with the transaction review on-device.': {
    fr: 'Poursuivez la vérification de la transaction sur l’appareil.',
    es: 'Continúa la revisión de la transacción en el dispositivo.'
  },
  'Reject the request on the device.': {
    fr: 'Refusez la demande sur l’appareil.',
    es: 'Rechaza la solicitud en el dispositivo.'
  },
  'Copy failed': { fr: 'Échec de la copie', es: 'Error al copiar' },
  'Could not delete wallet': {
    fr: 'Impossible de supprimer le portefeuille',
    es: 'No se pudo eliminar la cartera'
  },
  'Could not discard address': {
    fr: 'Impossible d’écarter l’adresse',
    es: 'No se pudo descartar la dirección'
  },
  'Could not generate QR code': {
    fr: 'Impossible de générer le code QR',
    es: 'No se pudo generar el código QR'
  },
  'Could not generate address': {
    fr: 'Impossible de générer l’adresse',
    es: 'No se pudo generar la dirección'
  },
  'Could not load addresses': {
    fr: 'Impossible de charger les adresses',
    es: 'No se pudieron cargar las direcciones'
  },
  'Could not load coins': {
    fr: 'Impossible de charger les pièces',
    es: 'No se pudieron cargar las monedas'
  },
  'Could not load transactions': {
    fr: 'Impossible de charger les transactions',
    es: 'No se pudieron cargar las transacciones'
  },
  'Could not load wallet': {
    fr: 'Impossible de charger le portefeuille',
    es: 'No se pudo cargar la cartera'
  },
  'Could not open wallet': {
    fr: 'Impossible d’ouvrir le portefeuille',
    es: 'No se pudo abrir la cartera'
  },
  'Could not prepare payment': {
    fr: 'Impossible de préparer le paiement',
    es: 'No se pudo preparar el pago'
  },
  'Could not read PSBT': { fr: 'Impossible de lire la PSBT', es: 'No se pudo leer la PSBT' },
  'Could not read PSBT file': {
    fr: 'Impossible de lire le fichier PSBT',
    es: 'No se pudo leer el archivo PSBT'
  },
  'Could not read backup': {
    fr: 'Impossible de lire la sauvegarde',
    es: 'No se pudo leer la copia de seguridad'
  },
  'Could not save PSBT': {
    fr: 'Impossible d’enregistrer la PSBT',
    es: 'No se pudo guardar la PSBT'
  },
  'Could not save payment draft': {
    fr: 'Impossible d’enregistrer le brouillon de paiement',
    es: 'No se pudo guardar el borrador de pago'
  },
  'Could not discard payment draft': {
    fr: 'Impossible de supprimer le brouillon de paiement',
    es: 'No se pudo descartar el borrador de pago'
  },
  'Saving payment draft…': {
    fr: 'Enregistrement du brouillon de paiement…',
    es: 'Guardando el borrador de pago…'
  },
  'Could not show saved PSBT': {
    fr: 'Impossible d’afficher la PSBT enregistrée',
    es: 'No se pudo mostrar la PSBT guardada'
  },
  'Could not show saved backup': {
    fr: 'Impossible d’afficher la sauvegarde enregistrée',
    es: 'No se pudo mostrar la copia de seguridad guardada'
  },
  'Could not show saved file': {
    fr: 'Impossible d’afficher le fichier enregistré',
    es: 'No se pudo mostrar el archivo guardado'
  },
  'Could not update automatic lock': {
    fr: 'Impossible de mettre à jour le verrouillage automatique',
    es: 'No se pudo actualizar el bloqueo automático'
  },
  'Could not update coins': {
    fr: 'Impossible de mettre à jour les pièces',
    es: 'No se pudieron actualizar las monedas'
  },
  'Descriptor backup not saved': {
    fr: 'Sauvegarde du descripteur non enregistrée',
    es: 'Copia del descriptor no guardada'
  },
  'Descriptor backup ready': {
    fr: 'Sauvegarde du descripteur prête',
    es: 'Copia del descriptor lista'
  },
  'Descriptor backup saved': {
    fr: 'Sauvegarde du descripteur enregistrée',
    es: 'Copia del descriptor guardada'
  },
  'Descriptors were restored. Run a full rescan before relying on the balance.': {
    fr: 'Les descripteurs ont été restaurés. Effectuez une analyse complète avant de vous fier au solde.',
    es: 'Los descriptores se restauraron. Ejecuta un escaneo completo antes de confiar en el saldo.'
  },
  'Import recorded': { fr: 'Importation enregistrée', es: 'Importación registrada' },
  'Some fee estimates are unavailable': {
    fr: 'Certaines estimations de frais sont indisponibles',
    es: 'Algunas estimaciones de comisión no están disponibles'
  },
  'Choose an available estimate or enter a custom rate.': {
    fr: 'Choisissez une estimation disponible ou saisissez un taux personnalisé.',
    es: 'Elige una estimación disponible o introduce una tarifa personalizada.'
  },
  'Fee estimates unavailable': {
    fr: 'Estimations de frais indisponibles',
    es: 'Estimaciones de comisión no disponibles'
  },
  'First address copied': { fr: 'Première adresse copiée', es: 'Primera dirección copiada' },
  'First confirmation': { fr: 'Première confirmation', es: 'Primera confirmación' },
  'Full rescan complete': { fr: 'Analyse complète terminée', es: 'Escaneo completo finalizado' },
  'Hardware signature added': {
    fr: 'Signature matérielle ajoutée',
    es: 'Firma del dispositivo añadida'
  },
  'Hardware signer name updated': {
    fr: 'Nom du signataire matériel mis à jour',
    es: 'Nombre del firmante físico actualizado'
  },
  'Hardware signer added': { fr: 'Signataire matériel ajouté', es: 'Firmante físico añadido' },
  'Hardware signer unlocked': {
    fr: 'Signataire matériel déverrouillé',
    es: 'Firmante físico desbloqueado'
  },
  'Continuing with this signer now.': {
    fr: 'Poursuite avec ce signataire.',
    es: 'Continuando ahora con este firmante.'
  },
  'Device status refreshed. Select this signer to continue.': {
    fr: 'État de l’appareil actualisé. Sélectionnez ce signataire pour continuer.',
    es: 'Estado del dispositivo actualizado. Selecciona este firmante para continuar.'
  },
  'Health check needs attention': {
    fr: 'Le contrôle d’état requiert votre attention',
    es: 'La comprobación de estado requiere atención'
  },
  'Health-check status unavailable': {
    fr: 'État du contrôle indisponible',
    es: 'Estado de comprobación no disponible'
  },
  'Import and verify it on the Coldcard before signing.': {
    fr: 'Importez-la et vérifiez-la sur la Coldcard avant de signer.',
    es: 'Impórtala y verifícala en la Coldcard antes de firmar.'
  },
  'Import it on every Coldcard signer, then verify the policy on-device.': {
    fr: 'Importez-la sur chaque signataire Coldcard, puis vérifiez la politique sur l’appareil.',
    es: 'Impórtala en cada firmante Coldcard y verifica la política en el dispositivo.'
  },
  'Import it on the Coldcard and verify the policy details.': {
    fr: 'Importez-la sur la Coldcard et vérifiez les détails de la politique.',
    es: 'Impórtala en la Coldcard y verifica los detalles de la política.'
  },
  'It will not be offered for payment again.': {
    fr: 'Elle ne sera plus proposée pour recevoir un paiement.',
    es: 'No se volverá a ofrecer para recibir un pago.'
  },
  'Local coordinator data was removed. Your verified descriptor backup remains recoverable.': {
    fr: 'Les données locales du coordinateur ont été supprimées. Votre sauvegarde vérifiée du descripteur reste récupérable.',
    es: 'Se eliminaron los datos locales del coordinador. La copia verificada del descriptor sigue siendo recuperable.'
  },
  'Local signature discarded': { fr: 'Signature locale écartée', es: 'Firma local descartada' },
  'Local wallet data and encrypted key material were removed.': {
    fr: 'Les données locales du portefeuille et les clés chiffrées ont été supprimées.',
    es: 'Se eliminaron los datos locales de la cartera y el material de claves cifrado.'
  },
  'Maximum unavailable': { fr: 'Maximum indisponible', es: 'Máximo no disponible' },
  'Multisig setup resumed': {
    fr: 'Configuration multisignature reprise',
    es: 'Configuración multifirma reanudada'
  },
  'Multisig wallet created': {
    fr: 'Portefeuille multisignature créé',
    es: 'Cartera multifirma creada'
  },
  'Network setup reused': {
    fr: 'Configuration réseau réutilisée',
    es: 'Configuración de red reutilizada'
  },
  'New address ready': { fr: 'Nouvelle adresse prête', es: 'Nueva dirección lista' },
  'Node saved and verified': { fr: 'Nœud enregistré et vérifié', es: 'Nodo guardado y verificado' },
  'Node unavailable': { fr: 'Nœud indisponible', es: 'Nodo no disponible' },
  'Now choose its standard or hidden wallet.': {
    fr: 'Choisissez maintenant son portefeuille standard ou masqué.',
    es: 'Elige ahora su cartera estándar u oculta.'
  },
  'Reading its public account key now.': {
    fr: 'Lecture de sa clé publique de compte.',
    es: 'Leyendo ahora su clave pública de cuenta.'
  },
  'PDF not saved': { fr: 'PDF non enregistré', es: 'PDF no guardado' },
  'PDF saved': { fr: 'PDF enregistré', es: 'PDF guardado' },
  'PSBT copied': { fr: 'PSBT copiée', es: 'PSBT copiada' },
  'PSBT saved': { fr: 'PSBT enregistrée', es: 'PSBT guardada' },
  'Payment canceled': { fr: 'Paiement annulé', es: 'Pago cancelado' },
  'Label saved': {
    fr: 'Libellé enregistré',
    es: 'Etiqueta guardada'
  },
  'Policy status unavailable': {
    fr: 'État de la politique indisponible',
    es: 'Estado de la política no disponible'
  },
  'Public descriptor ready': { fr: 'Descripteur public prêt', es: 'Descriptor público listo' },
  'Public signer imported': { fr: 'Signataire public importé', es: 'Firmante público importado' },
  'Public watch-only descriptor copied.': {
    fr: 'Descripteur public d’observation copié.',
    es: 'Descriptor público de solo lectura copiado.'
  },
  'Receive address ready': { fr: 'Adresse de réception prête', es: 'Dirección de recepción lista' },
  'Recipient address copied': {
    fr: 'Adresse du destinataire copiée',
    es: 'Dirección del destinatario copiada'
  },
  'Recovery backup verified': {
    fr: 'Sauvegarde de récupération vérifiée',
    es: 'Copia de recuperación verificada'
  },
  'Resuming the signer health check.': {
    fr: 'Reprise du contrôle d’état du signataire.',
    es: 'Reanudando la comprobación del firmante.'
  },
  'Verifying the address now.': {
    fr: 'Vérification de l’adresse.',
    es: 'Verificando ahora la dirección.'
  },
  'Return when your written recovery words are available.': {
    fr: 'Revenez lorsque vos mots de récupération écrits sont disponibles.',
    es: 'Vuelve cuando tengas disponibles tus palabras de recuperación escritas.'
  },
  'Scanning again for its public fingerprint.': {
    fr: 'Nouvelle recherche de son empreinte publique.',
    es: 'Buscando de nuevo su huella pública.'
  },
  'Scanning again so you can select this signer.': {
    fr: 'Nouvelle recherche pour vous permettre de sélectionner ce signataire.',
    es: 'Buscando de nuevo para que puedas seleccionar este firmante.'
  },
  'Scanning again so you can verify the unchanged address.': {
    fr: 'Nouvelle recherche pour vérifier que l’adresse est inchangée.',
    es: 'Buscando de nuevo para verificar que la dirección no ha cambiado.'
  },
  'Select and copy it manually.': {
    fr: 'Sélectionnez-la et copiez-la manuellement.',
    es: 'Selecciónala y cópiala manualmente.'
  },
  'Select and copy the address manually.': {
    fr: 'Sélectionnez et copiez l’adresse manuellement.',
    es: 'Selecciona y copia la dirección manualmente.'
  },
  'Incoming payments and receive addresses refreshed.': {
    fr: 'Les paiements entrants et les adresses de réception ont été actualisés.',
    es: 'Se actualizaron los pagos entrantes y las direcciones de recepción.'
  },
  'Refresh payments': {
    fr: 'Actualiser les paiements',
    es: 'Actualizar pagos'
  },
  'Refresh activity': { fr: 'Actualiser l’activité', es: 'Actualizar actividad' },
  'Refreshing activity…': {
    fr: 'Actualisation de l’activité…',
    es: 'Actualizando actividad…'
  },
  'Transactions refreshed.': {
    fr: 'Transactions actualisées.',
    es: 'Transacciones actualizadas.'
  },
  'Could not refresh activity.': {
    fr: 'Impossible d’actualiser l’activité.',
    es: 'No se pudo actualizar la actividad.'
  },
  'Refreshing payments…': {
    fr: 'Actualisation des paiements…',
    es: 'Actualizando pagos…'
  },
  'Setup discarded': { fr: 'Configuration abandonnée', es: 'Configuración descartada' },
  'Signature added': { fr: 'Signature ajoutée', es: 'Firma añadida' },
  'Signed PSBT file loaded': {
    fr: 'Fichier PSBT signé chargé',
    es: 'Archivo PSBT firmado cargado'
  },
  'Signed PSBT merged': { fr: 'PSBT signée fusionnée', es: 'PSBT firmada combinada' },
  'Signed PSBT rejected': { fr: 'PSBT signée rejetée', es: 'PSBT firmada rechazada' },
  'Signed PSBT validated': { fr: 'PSBT signée validée', es: 'PSBT firmada validada' },
  'Signer already added': { fr: 'Signataire déjà ajouté', es: 'Firmante ya añadido' },
  'Signer removed': { fr: 'Signataire supprimé', es: 'Firmante eliminado' },
  'Signer renamed': { fr: 'Signataire renommé', es: 'Firmante renombrado' },
  'Signer verified': { fr: 'Signataire vérifié', es: 'Firmante verificado' },
  'Signing and verification screens now use the new local name.': {
    fr: 'Les écrans de signature et de vérification utilisent désormais le nouveau nom local.',
    es: 'Las pantallas de firma y verificación usan ahora el nuevo nombre local.'
  },
  'Sync failed': { fr: 'Échec de la synchronisation', es: 'Error de sincronización' },
  'Tap Copy address to copy it.': {
    fr: 'Touchez Copier l’adresse pour la copier.',
    es: 'Pulsa Copiar dirección para copiarla.'
  },
  'The device returned the correct first address. Continue to transaction signing.': {
    fr: 'L’appareil a renvoyé la bonne première adresse. Poursuivez avec la signature de la transaction.',
    es: 'El dispositivo devolvió la primera dirección correcta. Continúa con la firma de la transacción.'
  },
  'The exact comparison address is on your clipboard.': {
    fr: 'L’adresse exacte de comparaison est dans le presse-papiers.',
    es: 'La dirección exacta de comparación está en el portapapeles.'
  },
  'The label is stored locally.': {
    fr: 'Le libellé est enregistré localement.',
    es: 'La etiqueta se guarda localmente.'
  },
  'The label is stored with the wallet.': {
    fr: 'Le libellé est enregistré avec le portefeuille.',
    es: 'La etiqueta se guarda con la cartera.'
  },
  'The previously unlabeled received output now has known local provenance.': {
    fr: 'La sortie reçue auparavant sans libellé possède désormais une provenance locale connue.',
    es: 'La salida recibida que no tenía etiqueta ahora tiene una procedencia local conocida.'
  },
  'The public wallet backup was saved.': {
    fr: 'La sauvegarde publique du portefeuille a été enregistrée.',
    es: 'La copia pública de la cartera se guardó.'
  },
  'The public wallet backup was written to the selected file.': {
    fr: 'La sauvegarde publique du portefeuille a été écrite dans le fichier sélectionné.',
    es: 'La copia pública de la cartera se escribió en el archivo seleccionado.'
  },
  'The public wallet descriptor was written to the selected file.': {
    fr: 'Le descripteur public du portefeuille a été écrit dans le fichier sélectionné.',
    es: 'El descriptor público de la cartera se escribió en el archivo seleccionado.'
  },
  'The saved public multisig draft was removed.': {
    fr: 'Le brouillon multisignature public enregistré a été supprimé.',
    es: 'Se eliminó el borrador multifirma público guardado.'
  },
  'The transaction and any collected signatures were discarded.': {
    fr: 'La transaction et toutes les signatures recueillies ont été écartées.',
    es: 'Se descartaron la transacción y todas las firmas recopiladas.'
  },
  'The transaction details are unchanged and ready for hardware signing again.': {
    fr: 'Les détails de la transaction sont inchangés et prêts pour une nouvelle signature matérielle.',
    es: 'Los detalles de la transacción no cambiaron y están listos para volver a firmarse con el dispositivo.'
  },
  'The unfinished multisig wallet setup was removed.': {
    fr: 'La configuration inachevée du portefeuille multisignature a été supprimée.',
    es: 'Se eliminó la configuración incompleta de la cartera multifirma.'
  },
  'The unsigned transaction and any collected signatures were discarded.': {
    fr: 'La transaction non signée et toutes les signatures recueillies ont été écartées.',
    es: 'Se descartaron la transacción sin firmar y todas las firmas recopiladas.'
  },
  'The unsigned transaction was saved to the selected file.': {
    fr: 'La transaction non signée a été enregistrée dans le fichier sélectionné.',
    es: 'La transacción sin firmar se guardó en el archivo seleccionado.'
  },
  'The verification time was saved with this address.': {
    fr: 'L’heure de vérification a été enregistrée avec cette adresse.',
    es: 'La hora de verificación se guardó con esta dirección.'
  },
  'This signer is ready for transaction review.': {
    fr: 'Ce signataire est prêt pour la vérification des transactions.',
    es: 'Este firmante está listo para revisar transacciones.'
  },
  'This watch-only backup cannot sign, but it reveals wallet activity.': {
    fr: 'Cette sauvegarde d’observation ne peut pas signer, mais elle révèle l’activité du portefeuille.',
    es: 'Esta copia de solo lectura no puede firmar, pero revela la actividad de la cartera.'
  },
  'Transaction ID copied': {
    fr: 'Identifiant de transaction copié',
    es: 'ID de transacción copiado'
  },
  'Transaction broadcast': { fr: 'Transaction diffusée', es: 'Transacción difundida' },
  'Trezor unlock unavailable': {
    fr: 'Déverrouillage Trezor indisponible',
    es: 'Desbloqueo de Trezor no disponible'
  },
  'Trezor unlocked': { fr: 'Trezor déverrouillé', es: 'Trezor desbloqueado' },
  'Use this file for a clean-profile recovery test.': {
    fr: 'Utilisez ce fichier pour un test de récupération dans un profil vierge.',
    es: 'Usa este archivo para una prueba de recuperación en un perfil limpio.'
  },
  'Wallet created': { fr: 'Portefeuille créé', es: 'Cartera creada' },
  'Wallet deleted': { fr: 'Portefeuille supprimé', es: 'Cartera eliminada' },
  'Wallet is offline': { fr: 'Le portefeuille est hors ligne', es: 'La cartera está sin conexión' },
  'Wallet is up to date': { fr: 'Le portefeuille est à jour', es: 'La cartera está actualizada' },
  'Wallet name updated': {
    fr: 'Nom du portefeuille mis à jour',
    es: 'Nombre de la cartera actualizado'
  },
  'Wallet not switched': {
    fr: 'Changement de portefeuille impossible',
    es: 'No se cambió de cartera'
  },
  'Wallet policy verified': {
    fr: 'Politique du portefeuille vérifiée',
    es: 'Política de la cartera verificada'
  },
  'Wallet recovered': { fr: 'Portefeuille récupéré', es: 'Cartera recuperada' },
  'Wallet sync source updated': {
    fr: 'Source de synchronisation mise à jour',
    es: 'Fuente de sincronización actualizada'
  },
  'You can return to verification whenever you are ready.': {
    fr: 'Vous pourrez reprendre la vérification lorsque vous serez prêt.',
    es: 'Puedes volver a la verificación cuando quieras.'
  },
  'Your reconstructed word order matched this wallet.': {
    fr: 'L’ordre reconstitué des mots correspond à ce portefeuille.',
    es: 'El orden reconstruido de las palabras coincide con esta cartera.'
  },
  'Your recovery words remain available to reveal again before verification.': {
    fr: 'Vos mots de récupération restent disponibles pour être affichés à nouveau avant la vérification.',
    es: 'Tus palabras de recuperación siguen disponibles para volver a mostrarlas antes de la verificación.'
  },
  'Your written words matched this wallet.': {
    fr: 'Vos mots écrits correspondent à ce portefeuille.',
    es: 'Tus palabras escritas coinciden con esta cartera.'
  },
  '{processed} / {total} blocks': {
    fr: '{processed} / {total} blocs',
    es: '{processed} / {total} bloques'
  },
  '20 is standard. It controls address discovery, not block-scan speed.': {
    fr: '20 est la valeur standard. Elle contrôle la découverte des adresses, pas la vitesse d’analyse des blocs.',
    es: '20 es el valor estándar. Controla el descubrimiento de direcciones, no la velocidad del escaneo de bloques.'
  },
  'A birthday makes the first scan faster. Full history always remains available.': {
    fr: 'Une date de naissance accélère la première analyse. L’historique complet reste toujours disponible.',
    es: 'Una fecha de nacimiento acelera el primer escaneo. El historial completo siempre seguirá disponible.'
  },
  'Balance and activity remain unverified until the scan completes.': {
    fr: 'Le solde et l’activité restent non vérifiés jusqu’à la fin de l’analyse.',
    es: 'El saldo y la actividad permanecerán sin verificar hasta que termine el escaneo.'
  },
  'Birthday block {height} · gap limit {gap}': {
    fr: 'Bloc de naissance {height} · limite d’écart {gap}',
    es: 'Bloque de nacimiento {height} · límite de separación {gap}'
  },
  'Choose scan': { fr: 'Choisir l’analyse', es: 'Elegir escaneo' },
  'Choose the earliest block Groot should inspect before relying on balance or activity.': {
    fr: 'Choisissez le premier bloc que Groot doit examiner avant de vous fier au solde ou à l’activité.',
    es: 'Elige el primer bloque que Groot debe inspeccionar antes de confiar en el saldo o la actividad.'
  },
  'Choose where wallet history begins': {
    fr: 'Choisissez le début de l’historique du portefeuille',
    es: 'Elige dónde comienza el historial de la cartera'
  },
  'Complete or resume the first scan before relying on activity.': {
    fr: 'Terminez ou reprenez la première analyse avant de vous fier à l’activité.',
    es: 'Completa o reanuda el primer escaneo antes de confiar en la actividad.'
  },
  'Continue from the last safely saved block. Locking Groot will no longer stop this scan.': {
    fr: 'Reprenez depuis le dernier bloc enregistré en sécurité. Le verrouillage de Groot n’arrêtera plus cette analyse.',
    es: 'Continúa desde el último bloque guardado de forma segura. Bloquear Groot ya no detendrá este escaneo.'
  },
  'Existing wallet · use a birthday block': {
    fr: 'Portefeuille existant · utiliser un bloc de naissance',
    es: 'Cartera existente · usar un bloque de nacimiento'
  },
  'Existing wallet options': {
    fr: 'Options pour un portefeuille existant',
    es: 'Opciones para una cartera existente'
  },
  'First wallet-history scan': {
    fr: 'Première analyse de l’historique',
    es: 'Primer escaneo del historial'
  },
  'Full history · safest': {
    fr: 'Historique complet · le plus sûr',
    es: 'Historial completo · lo más seguro'
  },
  'Hide existing-wallet options': {
    fr: 'Masquer les options du portefeuille existant',
    es: 'Ocultar opciones de cartera existente'
  },
  'Address discovery options': {
    fr: 'Options de découverte des adresses',
    es: 'Opciones de descubrimiento de direcciones'
  },
  'Hide address discovery options': {
    fr: 'Masquer les options de découverte des adresses',
    es: 'Ocultar opciones de descubrimiento de direcciones'
  },
  'If uncertain, choose full history instead of guessing.': {
    fr: 'En cas de doute, choisissez l’historique complet plutôt que d’estimer.',
    es: 'Si no estás seguro, elige el historial completo en vez de adivinar.'
  },
  'New wallet · no earlier activity': {
    fr: 'Nouveau portefeuille · aucune activité antérieure',
    es: 'Cartera nueva · sin actividad anterior'
  },
  'Not now': { fr: 'Pas maintenant', es: 'Ahora no' },
  'Not verified yet': { fr: 'Pas encore vérifié', es: 'Aún sin verificar' },
  'Resume scan': { fr: 'Reprendre l’analyse', es: 'Reanudar escaneo' },
  'Resume wallet-history scan': {
    fr: 'Reprendre l’analyse de l’historique',
    es: 'Reanudar el escaneo del historial'
  },
  'Resuming…': { fr: 'Reprise…', es: 'Reanudando…' },
  'Saved progress: {percent}%': {
    fr: 'Progression enregistrée : {percent} %',
    es: 'Progreso guardado: {percent}%'
  },
  'Scan from genesis. This can take tens of minutes on Testnet4.': {
    fr: 'Analyser depuis le bloc initial. Cela peut prendre plusieurs dizaines de minutes sur Testnet4.',
    es: 'Escanear desde el bloque génesis. Puede tardar decenas de minutos en Testnet4.'
  },
  'Syncing · {percent}%': {
    fr: 'Synchronisation · {percent} %',
    es: 'Sincronizando · {percent}%'
  },
  'Starting wallet-history scan…': {
    fr: 'Démarrage de l’analyse de l’historique…',
    es: 'Iniciando el escaneo del historial…'
  },
  'Balance and activity will appear after the scan completes.': {
    fr: 'Le solde et l’activité apparaîtront une fois l’analyse terminée.',
    es: 'El saldo y la actividad aparecerán cuando termine el escaneo.'
  },
  'Start at the current chain tip. Fastest, but it will not find older payments.': {
    fr: 'Commencer à la pointe actuelle de la chaîne. C’est le plus rapide, mais les anciens paiements ne seront pas trouvés.',
    es: 'Empezar en la punta actual de la cadena. Es lo más rápido, pero no encontrará pagos anteriores.'
  },
  'Start before the wallet’s first payment. Earlier is safer; later is faster.': {
    fr: 'Commencez avant le premier paiement du portefeuille. Plus tôt est plus sûr ; plus tard est plus rapide.',
    es: 'Empieza antes del primer pago de la cartera. Más temprano es más seguro; más tarde es más rápido.'
  },
  'Start scan': { fr: 'Démarrer l’analyse', es: 'Iniciar escaneo' },
  'Starting scan…': { fr: 'Démarrage de l’analyse…', es: 'Iniciando escaneo…' },
  'The saved balance and activity now reflect the completed scan.': {
    fr: 'Le solde et l’activité enregistrés reflètent maintenant l’analyse terminée.',
    es: 'El saldo y la actividad guardados ya reflejan el escaneo completado.'
  },
  'Unverified balance': { fr: 'Solde non vérifié', es: 'Saldo sin verificar' },
  'Used only to authenticate this saved recovery operation.': {
    fr: 'Utilisé uniquement pour authentifier cette opération de récupération enregistrée.',
    es: 'Se usa únicamente para autenticar esta operación de recuperación guardada.'
  },
  'Wallet history not verified': {
    fr: 'Historique du portefeuille non vérifié',
    es: 'Historial de la cartera sin verificar'
  },
  'Wallet history start': {
    fr: 'Début de l’historique du portefeuille',
    es: 'Inicio del historial de la cartera'
  },
  'Wallet history verified': {
    fr: 'Historique du portefeuille vérifié',
    es: 'Historial de la cartera verificado'
  },
  'Wallet-history scan paused': {
    fr: 'Analyse de l’historique en pause',
    es: 'Escaneo del historial en pausa'
  }
} as const satisfies Record<string, Translation>;

export type CopyKey = keyof typeof copyCatalog;

function interpolate(message: string, values: MessageValues): string {
  return message.replace(/\{([A-Za-z][A-Za-z0-9]*)\}/g, (match, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : match
  );
}

export function translate(current: Locale, source: string, values: MessageValues = {}): string {
  const normalizedSource = source.replace(/\s+/g, ' ').trim();
  const translation = copyCatalog[normalizedSource as CopyKey];
  const message = current === 'en' || !translation ? source : translation[current];
  return interpolate(message, values);
}

const errorCategoryCopy = {
  invalid_credential: { fr: 'Identifiant incorrect.', es: 'Credencial incorrecta.' },
  wallet_locked: {
    fr: 'Déverrouillez le portefeuille pour continuer.',
    es: 'Desbloquea la cartera para continuar.'
  },
  network_unavailable: {
    fr: 'Bitcoin Core est indisponible. Vérifiez la connexion dans Réglages.',
    es: 'Bitcoin Core no está disponible. Comprueba la conexión en Ajustes.'
  },
  node_syncing: {
    fr: 'Bitcoin Core est encore en cours de synchronisation. Attendez qu’il ait atteint le dernier bloc vérifié du portefeuille, puis réessayez.',
    es: 'Bitcoin Core aún se está sincronizando. Espera a que alcance el último bloque verificado de la cartera e inténtalo de nuevo.'
  },
  node_history_unavailable: {
    fr: 'Bitcoin Core ne conserve plus les blocs nécessaires. Choisissez une date de création située dans l’historique conservé ou connectez un nœud d’archive.',
    es: 'Bitcoin Core ya no conserva los bloques necesarios. Elige un bloque de nacimiento dentro del historial conservado o conecta un nodo de archivo.'
  },
  hardware_unavailable: {
    fr: 'Le signataire matériel est indisponible. Vérifiez sa connexion et réessayez.',
    es: 'El firmante físico no está disponible. Comprueba la conexión e inténtalo de nuevo.'
  },
  hardware_wrong_network: {
    fr: 'Jade utilise un autre réseau Bitcoin. Vérifiez votre sauvegarde, puis restaurez Jade sur le même réseau que Groot.',
    es: 'Jade usa otra red de Bitcoin. Comprueba tu copia de seguridad y restaura Jade en la misma red que Groot.'
  },
  hardware_pairing_required: {
    fr: 'Associez cette BitBox dans BitBoxApp et vérifiez que BitBoxApp peut l’ouvrir. Quittez ensuite complètement BitBoxApp, puis relancez la recherche dans Groot.',
    es: 'Empareja esta BitBox en BitBoxApp y comprueba que BitBoxApp puede abrirla. Después, cierra BitBoxApp por completo y vuelve a buscar en Groot.'
  },
  hardware_policy_unsupported: {
    fr: 'La signature USB et l’affichage d’adresse ne sont pas disponibles pour cette politique Miniscript différée avec la version HWI intégrée à Groot. Utilisez le flux PSBT hors ligne.',
    es: 'La firma USB y la visualización de direcciones no están disponibles para esta política Miniscript diferida con la versión HWI integrada en Groot. Usa el flujo PSBT sin conexión.'
  },
  hardware_busy: {
    fr: 'Le signataire matériel est occupé. Terminez l’autre opération et réessayez.',
    es: 'El firmante físico está ocupado. Termina la otra operación e inténtalo de nuevo.'
  },
  hardware_timeout: {
    fr: 'Le signataire matériel n’a pas répondu à temps.',
    es: 'El firmante físico no respondió a tiempo.'
  },
  hardware_cancelled: {
    fr: 'L’opération matérielle a été annulée.',
    es: 'La operación del dispositivo se canceló.'
  },
  scan_cancelled: { fr: 'L’analyse a été annulée.', es: 'El escaneo se canceló.' },
  invalid_address: {
    fr: 'L’adresse Bitcoin n’est pas valide pour ce réseau.',
    es: 'La dirección de Bitcoin no es válida para esta red.'
  },
  invalid_payment_request: {
    fr: 'Le code QR n’est pas une demande de paiement Bitcoin valide pour ce réseau.',
    es: 'El código QR no es una solicitud de pago de Bitcoin válida para esta red.'
  },
  insufficient_funds: {
    fr: 'Le portefeuille ne dispose pas de fonds suffisants pour ce paiement et ses frais.',
    es: 'La cartera no tiene fondos suficientes para este pago y su comisión.'
  },
  fee_rate_too_low: {
    fr: 'Choisissez un taux supérieur au minimum de remplacement de la transaction initiale.',
    es: 'Elige una tasa superior al mínimo de reemplazo de la transacción original.'
  },
  rate_limited: {
    fr: 'Trop de tentatives. Attendez avant de réessayer.',
    es: 'Demasiados intentos. Espera antes de volver a intentarlo.'
  }
} as const;

export function localizedError(
  cause: unknown,
  current: Locale,
  fallback = 'Something went wrong. Try again.'
): string {
  if (
    cause instanceof Error &&
    'code' in cause &&
    (cause.code === 'network_unavailable' || cause.code === 'invalid_node_config') &&
    Object.hasOwn(localCoreErrorCopy, cause.message)
  ) {
    return translate(current, cause.message);
  }
  if (current === 'en') {
    if (cause && typeof cause === 'object' && 'code' in cause) {
      if (cause.code === 'network_unavailable')
        return 'Bitcoin Core is unavailable. Check the connection in Settings.';
      if (cause.code === 'invalid_payment_request')
        return 'This QR code is not a valid Bitcoin payment request for this network.';
      if (cause.code === 'internal_error') return fallback;
    }
    return cause instanceof Error ? cause.message : fallback;
  }
  if (cause && typeof cause === 'object' && 'code' in cause) {
    // Translate only allowlisted native spend-policy messages; unknown text
    // continues through the stable category fallback.
    if (
      cause instanceof Error &&
      ((cause.code === 'invalid_amount' && Object.hasOwn(spendPolicyCopy, cause.message)) ||
        (cause.code === 'insufficient_signatures' && Object.hasOwn(signerRoleCopy, cause.message)))
    ) {
      return translate(current, cause.message);
    }
    const category = errorCategoryCopy[String(cause.code) as keyof typeof errorCategoryCopy];
    if (category) return category[current];
  }
  if (cause instanceof Error) {
    const exact = translate(current, cause.message);
    if (exact !== cause.message) return exact;
  }
  const translatedFallback = translate(current, fallback);
  return translatedFallback === fallback
    ? current === 'fr'
      ? 'Une erreur est survenue. Réessayez.'
      : 'Se produjo un error. Inténtalo de nuevo.'
    : translatedFallback;
}
