import type { CatalogSection } from './types';

export const componentCopy = {
  'Camera access requires Groot’s secure app connection. Reopen the scanner in Groot.': {
    fr: 'La caméra nécessite la connexion sécurisée de Groot. Rouvrez le scanner dans Groot.',
    es: 'La cámara necesita la conexión segura de Groot. Vuelve a abrir el escáner en Groot.'
  },
  'The camera is being used by another app. Close its camera, then try again.': {
    fr: 'Une autre application utilise la caméra. Fermez sa caméra, puis réessayez.',
    es: 'Otra aplicación está usando la cámara. Cierra su cámara e inténtalo de nuevo.'
  },
  'Groot could not start the camera. Check its system permission, then try again.': {
    fr: 'Groot n’a pas pu démarrer la caméra. Vérifiez son autorisation dans les réglages système, puis réessayez.',
    es: 'Groot no pudo iniciar la cámara. Comprueba su permiso en los ajustes del sistema e inténtalo de nuevo.'
  },
  '{count} unique frame scanned': {
    fr: '{count} image unique analysée',
    es: '{count} fotograma único escaneado'
  },
  'This payment request is too large to scan safely.': {
    fr: 'Cette demande de paiement est trop volumineuse pour être analysée en sécurité.',
    es: 'Esta solicitud de pago es demasiado grande para escanearla de forma segura.'
  },
  'No usable camera is available. Connect a camera or enter the payment request manually.': {
    fr: 'Aucune caméra utilisable. Connectez une caméra ou saisissez la demande de paiement manuellement.',
    es: 'No hay ninguna cámara disponible. Conecta una cámara o introduce la solicitud de pago manualmente.'
  },
  'Too many QR frames. Restart the scan.': {
    fr: 'Trop d’images QR. Relancez l’analyse.',
    es: 'Demasiados fotogramas QR. Reinicia el escaneo.'
  },
  'Camera access was denied. Allow camera access for Groot, then try again.': {
    fr: 'L’accès à la caméra a été refusé. Autorisez Groot à l’utiliser, puis réessayez.',
    es: 'Se denegó el acceso a la cámara. Permite el acceso a Groot e inténtalo de nuevo.'
  },
  'No usable camera is available.': {
    fr: 'Aucune caméra utilisable.',
    es: 'No hay ninguna cámara disponible.'
  },
  '{count} unique frames scanned': {
    fr: '{count} images uniques analysées',
    es: '{count} fotogramas únicos escaneados'
  },
  'Allow camera': { fr: 'Autoriser la caméra', es: 'Permitir cámara' },
  'Allow camera access to scan this QR.': {
    fr: 'Autorisez la caméra pour scanner ce QR.',
    es: 'Permite el acceso a la cámara para escanear este QR.'
  },
  'Requesting camera permission…': {
    fr: 'Demande d’autorisation pour la caméra…',
    es: 'Solicitando permiso para la cámara…'
  },
  'Try camera again': { fr: 'Réessayer la caméra', es: 'Reintentar con la cámara' },
  'Open existing wallet': {
    fr: 'Ouvrir le portefeuille existant',
    es: 'Abrir la cartera existente'
  },
  'Coins spent together': { fr: 'Pièces dépensées ensemble', es: 'Monedas gastadas juntas' },
  'Spending these coins together publicly links their sources. Their labels are shown below.': {
    fr: 'Dépenser ces pièces ensemble relie publiquement leurs sources. Leurs libellés figurent ci-dessous.',
    es: 'Gastar estas monedas juntas vincula públicamente sus orígenes. Sus etiquetas aparecen abajo.'
  },
  'This payment spends one coin. Its labels are shown below.': {
    fr: 'Ce paiement dépense une pièce. Ses libellés figurent ci-dessous.',
    es: 'Este pago gasta una moneda. Sus etiquetas aparecen abajo.'
  },
  'No local labels': { fr: 'Aucun libellé local', es: 'Sin etiquetas locales' },
  'Some coin sources are unknown.': {
    fr: 'Certaines sources de pièces sont inconnues.',
    es: 'Se desconocen algunos orígenes de las monedas.'
  },
  'Some coins come from a reused address.': {
    fr: 'Certaines pièces proviennent d’une adresse réutilisée.',
    es: 'Algunas monedas proceden de una dirección reutilizada.'
  },
  'Enter a new device-local account name. Review the details on your device.': {
    fr: 'Saisissez un nouveau nom de compte local à l’appareil. Vérifiez les détails sur votre appareil.',
    es: 'Introduce un nuevo nombre de cuenta local al dispositivo. Revisa los detalles en tu dispositivo.'
  },
  'Build information copied': {
    fr: 'Informations de version copiées',
    es: 'Información de compilación copiada'
  },
  'Copy build information': {
    fr: 'Copier les informations de version',
    es: 'Copiar información de compilación'
  },
  'Copying…': { fr: 'Copie…', es: 'Copiando…' },
  '{label} copied': { fr: '{label} copié', es: '{label} copiado' },
  'Select and copy the {label} manually.': {
    fr: 'Sélectionnez et copiez manuellement {label}.',
    es: 'Selecciona y copia {label} manualmente.'
  },
  '{label} descriptor copied': {
    fr: 'Descripteur {label} copié',
    es: 'Descriptor {label} copiado'
  },
  'Received {amount} {unit} · Balance {balance} {unit}': {
    fr: 'Reçu {amount} {unit} · Solde {balance} {unit}',
    es: 'Recibido {amount} {unit} · Saldo {balance} {unit}'
  },
  'Received {amount} {unit} · First confirmation · Balance {balance} {unit}': {
    fr: 'Reçu {amount} {unit} · Première confirmation · Solde {balance} {unit}',
    es: 'Recibido {amount} {unit} · Primera confirmación · Saldo {balance} {unit}'
  },
  'Transaction confirmed · Balance {balance} {unit}': {
    fr: 'Transaction confirmée · Solde {balance} {unit}',
    es: 'Transacción confirmada · Saldo {balance} {unit}'
  },
  'Remaining wallet balance: {balance} {unit}': {
    fr: 'Solde restant du portefeuille : {balance} {unit}',
    es: 'Saldo restante de la cartera: {balance} {unit}'
  },
  'Trusted remote node': { fr: 'Nœud distant de confiance', es: 'Nodo remoto de confianza' },
  'Local Bitcoin Core': { fr: 'Bitcoin Core local', es: 'Bitcoin Core local' },
  'Available after unlock': {
    fr: 'Disponible après déverrouillage',
    es: 'Disponible después de desbloquear'
  },
  'Tor configured': { fr: 'Tor configuré', es: 'Tor configurado' },
  'Direct connection': { fr: 'Connexion directe', es: 'Conexión directa' },
  'P2P compact filters': { fr: 'Filtres compacts P2P', es: 'Filtros compactos P2P' },
  'Bitcoin Core RPC': { fr: 'RPC Bitcoin Core', es: 'RPC de Bitcoin Core' },
  'Bitcoin Core': { fr: 'Bitcoin Core', es: 'Bitcoin Core' },
  'Local or remote TLS': { fr: 'Local ou TLS distant', es: 'Local o TLS remoto' },
  'Wallet locked': { fr: 'Portefeuille verrouillé', es: 'Cartera bloqueada' },
  'Node reachable': { fr: 'Nœud accessible', es: 'Nodo accesible' },
  'Checking node…': { fr: 'Vérification du nœud…', es: 'Comprobando nodo…' },
  'Checking…': { fr: 'Vérification…', es: 'Comprobando…' },
  'Unlock to check': { fr: 'Déverrouillez pour vérifier', es: 'Desbloquea para comprobar' },
  'View less details': { fr: 'Voir moins de détails', es: 'Ver menos detalles' },
  'Network tip': { fr: 'Sommet du réseau', es: 'Altura de la red' },
  'Check again': { fr: 'Vérifier à nouveau', es: 'Comprobar de nuevo' },
  'Label hidden': { fr: 'Libellé masqué', es: 'Etiqueta oculta' },
  '{network} network status': { fr: 'État du réseau {network}', es: 'Estado de la red {network}' },
  '. The prefix and six-character checksum differ; Rust verified that both decode to the identical Bitcoin output script.':
    {
      fr: '. Le préfixe et la somme de contrôle à six caractères diffèrent ; Rust a vérifié que les deux correspondent au même script de sortie Bitcoin.',
      es: '. El prefijo y la suma de comprobación de seis caracteres difieren; Rust verificó que ambos corresponden al mismo script de salida de Bitcoin.'
    },
  '· keep the scanner steady': {
    fr: '· maintenez le scanner immobile',
    es: '· mantén el escáner estable'
  },
  'Account name': { fr: 'Nom du compte', es: 'Nombre de la cuenta' },
  'Account path': { fr: 'Chemin du compte', es: 'Ruta de la cuenta' },
  'Activity sync': { fr: 'Synchronisation de l’activité', es: 'Sincronización de actividad' },
  'Address details': { fr: 'Détails de l’adresse', es: 'Detalles de la dirección' },
  'Address index': { fr: 'Index de l’adresse', es: 'Índice de la dirección' },
  'Address type': { fr: 'Type d’adresse', es: 'Tipo de dirección' },
  Any: { fr: 'N’importe lequel', es: 'Cualquiera' },
  'Ask Trezor for a fresh layout': {
    fr: 'Demander une nouvelle disposition au Trezor',
    es: 'Pedir una nueva disposición al Trezor'
  },
  'B”.': { fr: 'B ».', es: 'B”.' },
  bcrt1: { fr: 'bcrt1', es: 'bcrt1' },
  Block: { fr: 'Bloc', es: 'Bloque' },
  Change: { fr: 'Monnaie', es: 'Cambio' },
  'Change address': { fr: 'Adresse de monnaie', es: 'Dirección de cambio' },
  'Change descriptor': { fr: 'Descripteur de monnaie', es: 'Descriptor de cambio' },
  'Check signer': { fr: 'Contrôler le signataire', es: 'Comprobar firmante' },
  'Checking wallet identity…': {
    fr: 'Vérification de l’identité du portefeuille…',
    es: 'Comprobando la identidad de la cartera…'
  },
  'Checking wallet lock state': {
    fr: 'Vérification du verrouillage du portefeuille',
    es: 'Comprobando el bloqueo de la cartera'
  },
  'Could not stop hardware operation': {
    fr: 'Impossible d’arrêter l’opération du signataire',
    es: 'No se pudo detener la operación del firmante'
  },
  'Locking wallet…': {
    fr: 'Verrouillage du portefeuille…',
    es: 'Bloqueando la cartera…'
  },
  'Coldcard cannot learn this multisig policy automatically over Groot’s USB signing connection.': {
    fr: 'Coldcard ne peut pas apprendre automatiquement cette politique multisignature via la connexion de signature USB de Groot.',
    es: 'Coldcard no puede aprender automáticamente esta política multifirma mediante la conexión USB de firma de Groot.'
  },
  'Coldcard setup was not recorded': {
    fr: 'La configuration Coldcard n’a pas été consignée',
    es: 'La configuración de Coldcard no se registró'
  },
  Confirmations: { fr: 'Confirmations', es: 'Confirmaciones' },
  Connection: { fr: 'Connexion', es: 'Conexión' },
  'Continue to signing': { fr: 'Continuer vers la signature', es: 'Continuar a la firma' },
  'Complete policy registration': {
    fr: 'Terminer l’enregistrement de la politique',
    es: 'Completar el registro de la política'
  },
  'Inspect fingerprints, paths, and xpubs before approving.': {
    fr: 'Vérifiez les empreintes, chemins et xpubs avant d’approuver.',
    es: 'Comprueba huellas, rutas y xpubs antes de aprobar.'
  },
  'Copy change descriptor': {
    fr: 'Copier le descripteur de monnaie',
    es: 'Copiar descriptor de cambio'
  },
  'Copy receive descriptor': {
    fr: 'Copier le descripteur de réception',
    es: 'Copiar descriptor de recepción'
  },
  'Copy wallet descriptor': {
    fr: 'Copier le descripteur du portefeuille',
    es: 'Copiar descriptor de la cartera'
  },
  'Core service tip': { fr: 'Hauteur du service Core', es: 'Altura del servicio Core' },
  'Create or recover another wallet': {
    fr: 'Créer ou récupérer un autre portefeuille',
    es: 'Crear o recuperar otra cartera'
  },
  Created: { fr: 'Créée', es: 'Creada' },
  Custom: { fr: 'Personnalisé', es: 'Personalizado' },
  Date: { fr: 'Date', es: 'Fecha' },
  'Delete last': { fr: 'Supprimer le dernier', es: 'Borrar último' },
  Derivation: { fr: 'Dérivation', es: 'Derivación' },
  'Derivation path': { fr: 'Chemin de dérivation', es: 'Ruta de derivación' },
  Discard: { fr: 'Abandonner', es: 'Descartar' },
  'Discard setup': { fr: 'Abandonner la configuration', es: 'Descartar configuración' },
  'displays the Regtest script with a': {
    fr: 'affiche le script Regtest avec un préfixe',
    es: 'muestra el script de Regtest con un prefijo'
  },
  'Dummy data only · Never use real funds or recovery words': {
    fr: 'Données fictives uniquement · N’utilisez jamais de vrais fonds ni mots de récupération',
    es: 'Solo datos ficticios · Nunca uses fondos ni palabras de recuperación reales'
  },
  'Edit name': { fr: 'Modifier le nom', es: 'Editar nombre' },
  'Estimate unavailable · Enter a custom rate': {
    fr: 'Estimation indisponible · Saisissez un taux personnalisé',
    es: 'Estimación no disponible · Introduce una tasa personalizada'
  },
  'Estimated fee': { fr: 'Frais estimés', es: 'Comisión estimada' },
  'Fee / broadcast': { fr: 'Frais / diffusion', es: 'Comisión / difusión' },
  'Fee rate': { fr: 'Taux de frais', es: 'Tasa de comisión' },
  'For each PIN digit on Trezor, tap the blank cell in the same location.': {
    fr: 'Pour chaque chiffre du PIN sur Trezor, touchez la case vide au même emplacement.',
    es: 'Para cada dígito del PIN en Trezor, pulsa la celda vacía en la misma posición.'
  },
  'Continue PIN entry': {
    fr: 'Continuer la saisie du PIN',
    es: 'Continuar con el PIN'
  },
  'Disconnect Trezor': { fr: 'Déconnectez Trezor', es: 'Desconecta Trezor' },
  Fingerprint: { fr: 'Empreinte', es: 'Huella' },
  'from this wallet': { fr: 'depuis ce portefeuille', es: 'desde esta cartera' },
  'Frozen coins are excluded from automatic and manual spending until you unfreeze them.': {
    fr: 'Les pièces gelées sont exclues des dépenses automatiques et manuelles jusqu’à leur dégel.',
    es: 'Las monedas congeladas se excluyen del gasto automático y manual hasta que las descongeles.'
  },
  'Generates addresses shared for incoming payments.': {
    fr: 'Génère les adresses communiquées pour recevoir des paiements.',
    es: 'Genera las direcciones compartidas para recibir pagos.'
  },
  'Generates private change addresses after spending.': {
    fr: 'Génère des adresses privées de monnaie après une dépense.',
    es: 'Genera direcciones privadas de cambio después de gastar.'
  },
  'Groot could not verify the wallet lock state.': {
    fr: 'Groot n’a pas pu vérifier l’état de verrouillage du portefeuille.',
    es: 'Groot no pudo verificar el estado de bloqueo de la cartera.'
  },
  'Groot could not open the unlock screen.': {
    fr: 'Groot n’a pas pu ouvrir l’écran de déverrouillage.',
    es: 'Groot no pudo abrir la pantalla de desbloqueo.'
  },
  'Groot could not verify this app build. Rebuild and reinstall the native app.': {
    fr: 'Groot n’a pas pu vérifier cette version de l’application. Recompilez et réinstallez l’application native.',
    es: 'Groot no pudo verificar esta compilación. Vuelve a compilar e instalar la aplicación nativa.'
  },
  'This Groot app contains mismatched components. Rebuild and reinstall the native app.': {
    fr: 'Cette application Groot contient des composants incompatibles. Recompilez et réinstallez l’application native.',
    es: 'Esta aplicación Groot contiene componentes incompatibles. Vuelve a compilar e instalar la aplicación nativa.'
  },
  'Groot v{version} · {commit}': {
    fr: 'Groot v{version} · {commit}',
    es: 'Groot v{version} · {commit}'
  },
  'Groot v{version} · {commit} · {network}': {
    fr: 'Groot v{version} · {commit} · {network}',
    es: 'Groot v{version} · {commit} · {network}'
  },
  'Groot v{version} · {commit} · BDK {network}': {
    fr: 'Groot v{version} · {commit} · BDK {network}',
    es: 'Groot v{version} · {commit} · BDK {network}'
  },
  'The native and web app builds do not match. Restart Groot with the correct build.': {
    fr: 'Les versions native et web de l’application ne correspondent pas. Redémarrez Groot avec la bonne version.',
    es: 'Las versiones nativa y web de la aplicación no coinciden. Reinicia Groot con la versión correcta.'
  },
  "Groot's current Ledger connection must authorize this policy again for each signing request. Keep this reference open until Ledger reaches the transaction.":
    {
      fr: 'La connexion Ledger actuelle de Groot doit autoriser à nouveau cette politique pour chaque demande de signature. Gardez cette référence ouverte jusqu’à ce que Ledger atteigne la transaction.',
      es: 'La conexión actual de Ledger con Groot debe volver a autorizar esta política para cada solicitud de firma. Mantén esta referencia abierta hasta que Ledger llegue a la transacción.'
    },
  'Hardware verified': { fr: 'Vérifiée sur le matériel', es: 'Verificada en el dispositivo' },
  'Hardware not verified': {
    fr: 'Non vérifiée sur le matériel',
    es: 'No verificada en el dispositivo'
  },
  'I compared the threshold and every signer key': {
    fr: 'J’ai comparé le seuil et chaque clé de signataire',
    es: 'He comparado el umbral y cada clave de firmante'
  },
  'Enter a new device-local account name. BitBox shows the script type, account path, every account xpub, and the first address; signer fingerprints remain a Groot reference.':
    {
      fr: 'Saisissez un nouveau nom de compte local à l’appareil. BitBox affiche le type de script, le chemin du compte, chaque xpub de compte et la première adresse ; les empreintes des signataires restent une référence dans Groot.',
      es: 'Introduce un nombre de cuenta nuevo y local al dispositivo. BitBox muestra el tipo de script, la ruta de la cuenta, cada xpub de cuenta y la primera dirección; las huellas de los firmantes siguen siendo una referencia en Groot.'
    },
  'I imported and verified this policy on': {
    fr: 'J’ai importé et vérifié cette politique sur',
    es: 'He importado y verificado esta política en'
  },
  'in a different order. Match the complete values, not the position.': {
    fr: 'dans un ordre différent. Comparez les valeurs complètes, pas leur position.',
    es: 'en un orden diferente. Compara los valores completos, no la posición.'
  },
  'Increase fee (RBF)': { fr: 'Augmenter les frais (RBF)', es: 'Aumentar comisión (RBF)' },
  Input: { fr: 'Entrée', es: 'Entrada' },
  Inputs: { fr: 'Entrées', es: 'Entradas' },
  'Interactive prototype': { fr: 'Prototype interactif', es: 'Prototipo interactivo' },
  'It is separate from the Groot wallet name. Try “Groot': {
    fr: 'Il est distinct du nom du portefeuille Groot. Essayez « Groot',
    es: 'Es distinto del nombre de la cartera de Groot. Prueba “Groot'
  },
  'Jade will show': { fr: 'Jade affichera', es: 'Jade mostrará' },
  'Keep descriptors private even though they cannot spend. They reveal every address in this wallet.':
    {
      fr: 'Gardez les descripteurs privés même s’ils ne peuvent pas dépenser. Ils révèlent toutes les adresses de ce portefeuille.',
      es: 'Mantén privados los descriptores aunque no puedan gastar. Revelan todas las direcciones de esta cartera.'
    },
  'Keep setup': { fr: 'Conserver la configuration', es: 'Conservar configuración' },
  'Key source': { fr: 'Source de la clé', es: 'Origen de la clave' },
  'keys must sign': { fr: 'clés doivent signer', es: 'claves deben firmar' },
  'Labels hidden': { fr: 'Libellés masqués', es: 'Etiquetas ocultas' },
  'Last verified': { fr: 'Dernière vérification', es: 'Última verificación' },
  'Ledger may label the keys @0 through @': {
    fr: 'Ledger peut nommer les clés de @0 à @',
    es: 'Ledger puede etiquetar las claves de @0 a @'
  },
  'Ledger will show': { fr: 'Ledger affichera', es: 'Ledger mostrará' },
  'Loading signer': { fr: 'Chargement du signataire', es: 'Cargando firmante' },
  'Loading wallet data…': {
    fr: 'Chargement des données du portefeuille…',
    es: 'Cargando datos de la cartera…'
  },
  'Locktime / RBF': { fr: 'Verrou temporel / RBF', es: 'Bloqueo temporal / RBF' },
  'Master fingerprint': { fr: 'Empreinte principale', es: 'Huella maestra' },
  'Match locations, not numbers': {
    fr: 'Faites correspondre les positions, pas les chiffres',
    es: 'Haz coincidir las posiciones, no los números'
  },
  'mempool.space cannot see local regtest transactions.': {
    fr: 'mempool.space ne peut pas voir les transactions Regtest locales.',
    es: 'mempool.space no puede ver las transacciones locales de Regtest.'
  },
  'Network fee': { fr: 'Frais réseau', es: 'Comisión de red' },
  'No device found': { fr: 'Aucun appareil trouvé', es: 'No se encontró ningún dispositivo' },
  'No wallet, signer seed, or bitcoin is deleted.': {
    fr: 'Aucun portefeuille, graine de signataire ni bitcoin n’est supprimé.',
    es: 'No se elimina ninguna cartera, semilla de firmante ni bitcoin.'
  },
  'Node credentials remain sealed until a wallet is unlocked.': {
    fr: 'Les identifiants du nœud restent scellés jusqu’au déverrouillage d’un portefeuille.',
    es: 'Las credenciales del nodo permanecen selladas hasta que se desbloquea una cartera.'
  },
  'Not checked yet': { fr: 'Pas encore contrôlé', es: 'Aún sin comprobar' },
  'on Regtest while Groot normally uses': {
    fr: 'sur Regtest alors que Groot utilise normalement',
    es: 'en Regtest mientras que Groot normalmente usa'
  },
  'Opening this shares the transaction lookup with mempool.space.': {
    fr: 'Ouvrir ce lien partage la recherche de transaction avec mempool.space.',
    es: 'Abrirlo comparte la consulta de la transacción con mempool.space.'
  },
  Outputs: { fr: 'Sorties', es: 'Salidas' },
  Path: { fr: 'Chemin', es: 'Ruta' },
  'policy approved. Show transaction': {
    fr: 'politique approuvée. Afficher la transaction',
    es: 'política aprobada. Mostrar transacción'
  },
  'policy, then compare the first address.': {
    fr: 'la politique, puis comparez la première adresse.',
    es: 'la política y compara la primera dirección.'
  },
  'Portable wallet descriptor': {
    fr: 'Descripteur portable du portefeuille',
    es: 'Descriptor portátil de la cartera'
  },
  'prefix for the same Bitcoin script.': {
    fr: 'pour le même script Bitcoin.',
    es: 'para el mismo script de Bitcoin.'
  },
  'Preparing QR…': { fr: 'Préparation du QR…', es: 'Preparando QR…' },
  'Priority fee': { fr: 'Frais prioritaires', es: 'Comisión prioritaria' },
  Privacy: { fr: 'Confidentialité', es: 'Privacidad' },
  'Public account key (xpub)': {
    fr: 'Clé publique du compte (xpub)',
    es: 'Clave pública de la cuenta (xpub)'
  },
  'Receive descriptor': { fr: 'Descripteur de réception', es: 'Descriptor de recepción' },
  'Refresh after connecting or unlocking another signer.': {
    fr: 'Actualisez après avoir connecté ou déverrouillé un autre signataire.',
    es: 'Actualiza después de conectar o desbloquear otro firmante.'
  },
  'Register the': { fr: 'Enregistrer la politique sur', es: 'Registrar la política en' },
  'Register this wallet on': {
    fr: 'Enregistrer ce portefeuille sur',
    es: 'Registrar esta cartera en'
  },
  'Reject if any value differs on': {
    fr: 'Refusez si une valeur diffère sur',
    es: 'Rechaza si algún valor difiere en'
  },
  'Replaced by': { fr: 'Remplacée par', es: 'Reemplazada por' },
  'Rescan devices': {
    fr: 'Rechercher à nouveau les appareils',
    es: 'Volver a buscar dispositivos'
  },
  'Resume setup': { fr: 'Reprendre la configuration', es: 'Reanudar configuración' },
  Retry: { fr: 'Réessayer', es: 'Reintentar' },
  'review & signing': { fr: 'vérification et signature', es: 'revisión y firma' },
  'sat/vB': { fr: 'sat/vB', es: 'sat/vB' },
  'Save Coldcard policy': {
    fr: 'Enregistrer la politique Coldcard',
    es: 'Guardar política de Coldcard'
  },
  'Scan again': { fr: 'Rechercher à nouveau', es: 'Buscar de nuevo' },
  'Self-spend': { fr: 'Auto-dépense', es: 'Autogasto' },
  'Set rate': { fr: 'Définir le taux', es: 'Establecer tasa' },
  'Show compact address': { fr: 'Afficher l’adresse compacte', es: 'Mostrar dirección compacta' },
  shows: { fr: 'affiche', es: 'muestra' },
  'Signer check': { fr: 'Contrôle du signataire', es: 'Comprobación del firmante' },
  'Signer fingerprint': { fr: 'Empreinte du signataire', es: 'Huella del firmante' },
  'Signer keys to compare': {
    fr: 'Clés de signataires à comparer',
    es: 'Claves de firmantes para comparar'
  },
  'Review all signer public keys': {
    fr: 'Vérifier toutes les clés publiques des signataires',
    es: 'Revisar todas las claves públicas de los firmantes'
  },
  'Open while reviewing the values shown by the device.': {
    fr: 'Ouvrez pendant la vérification des valeurs affichées par l’appareil.',
    es: 'Ábrela mientras revisas los valores mostrados por el dispositivo.'
  },
  'Review all signer public keys below while Ledger shows each key.': {
    fr: 'Vérifiez toutes les clés publiques des signataires ci-dessous pendant que Ledger affiche chaque clé.',
    es: 'Revisa todas las claves públicas de los firmantes mientras Ledger muestra cada clave.'
  },
  'First address reference': {
    fr: 'Référence de la première adresse',
    es: 'Referencia de la primera dirección'
  },
  'Compare this when it appears on the device.': {
    fr: 'Comparez-la lorsqu’elle apparaît sur l’appareil.',
    es: 'Compárala cuando aparezca en el dispositivo.'
  },
  'Compare every signer key and the first address on Ledger.': {
    fr: 'Comparez chaque clé de signataire et la première adresse sur Ledger.',
    es: 'Compara cada clave de firmante y la primera dirección en Ledger.'
  },
  'Review & sign on {device}': {
    fr: 'Vérifier et signer sur {device}',
    es: 'Revisar y firmar en {device}'
  },
  '{device} shows this after policy approval.': {
    fr: '{device} l’affiche après l’approbation de la politique.',
    es: '{device} la muestra después de aprobar la política.'
  },
  'Review on BitBox': { fr: 'Vérification sur BitBox', es: 'Revisión en BitBox' },
  'Review on {device}': {
    fr: 'Vérifier sur {device}',
    es: 'Revisar en {device}'
  },
  'Signer name': { fr: 'Nom du signataire', es: 'Nombre del firmante' },
  'signers · fingerprint, path, and public key': {
    fr: 'signataires · empreinte, chemin et clé publique',
    es: 'firmantes · huella, ruta y clave pública'
  },
  'Signing with': { fr: 'Signature avec', es: 'Firmando con' },
  'Spaces are visual only. Copy always uses the exact address.': {
    fr: 'Les espaces sont uniquement visuels. La copie utilise toujours l’adresse exacte.',
    es: 'Los espacios son solo visuales. Al copiar siempre se usa la dirección exacta.'
  },
  'Spaces are visual only. Copy always uses the exact value.': {
    fr: 'Les espaces sont uniquement visuels. La copie utilise toujours la valeur exacte.',
    es: 'Los espacios son solo visuales. Al copiar siempre se usa el valor exacto.'
  },
  'Speed up confirmation': {
    fr: 'Accélérer la confirmation',
    es: 'Acelerar la confirmación'
  },
  'Review additional fee': {
    fr: 'Vérifier les frais supplémentaires',
    es: 'Revisar la comisión adicional'
  },
  'Review the additional network fee before signing.': {
    fr: 'Vérifiez les frais réseau supplémentaires avant de signer.',
    es: 'Revisa la comisión de red adicional antes de firmar.'
  },
  'Spending policy': { fr: 'Politique de dépense', es: 'Política de gasto' },
  'Standard multipath form: branch 0 receives, branch 1 creates change.': {
    fr: 'Forme multichemin standard : la branche 0 reçoit, la branche 1 crée la monnaie.',
    es: 'Forma multirruta estándar: la rama 0 recibe y la rama 1 crea cambio.'
  },
  Start: { fr: 'Début', es: 'Inicio' },
  Status: { fr: 'État', es: 'Estado' },
  tb1: { fr: 'tb1', es: 'tb1' },
  'The brighter first and last groups are the quickest comparison points. Spaces are visual only; copying uses the exact address.':
    {
      fr: 'Les premiers et derniers groupes plus lumineux sont les points de comparaison les plus rapides. Les espaces sont uniquement visuels ; la copie utilise l’adresse exacte.',
      es: 'Los primeros y últimos grupos más brillantes son los puntos de comparación más rápidos. Los espacios son solo visuales; al copiar se usa la dirección exacta.'
    },
  'The label is permanent. Spaces above are visual only; copying always uses the exact address.': {
    fr: 'Le libellé est permanent. Les espaces ci-dessus sont uniquement visuels ; la copie utilise toujours l’adresse exacte.',
    es: 'La etiqueta es permanente. Los espacios superiores son solo visuales; al copiar siempre se usa la dirección exacta.'
  },
  'The labels are permanent. Spaces above are visual only; copying always uses the exact address.':
    {
      fr: 'Les libellés sont permanents. Les espaces ci-dessus sont uniquement visuels ; la copie utilise toujours l’adresse exacte.',
      es: 'Las etiquetas son permanentes. Los espacios superiores son solo visuales; al copiar siempre se usa la dirección exacta.'
    },
  'This device': { fr: 'Cet appareil', es: 'Este dispositivo' },
  'Trezor disconnection required': {
    fr: 'Déconnexion de Trezor requise',
    es: 'Debes desconectar Trezor'
  },
  'I disconnected Trezor': {
    fr: 'J’ai déconnecté Trezor',
    es: 'He desconectado Trezor'
  },
  'Unplug Trezor to cancel the PIN request, then close this dialog.': {
    fr: 'Débranchez Trezor pour annuler la demande de PIN, puis fermez cette fenêtre.',
    es: 'Desconecta Trezor para cancelar la solicitud de PIN y luego cierra esta ventana.'
  },
  'This exact address was shown on and matched by a saved hardware signer. The verification applies only to this address.':
    {
      fr: 'Cette adresse exacte a été affichée et confirmée par un signataire matériel enregistré. La vérification s’applique uniquement à cette adresse.',
      es: 'Esta dirección exacta se mostró y se verificó con un firmante físico guardado. La verificación solo se aplica a esta dirección.'
    },
  'This records your on-device check for this wallet and signer fingerprint.': {
    fr: 'Cela consigne votre contrôle sur l’appareil pour ce portefeuille et cette empreinte de signataire.',
    es: 'Esto registra tu comprobación en el dispositivo para esta cartera y esta huella de firmante.'
  },
  'to this wallet': { fr: 'vers ce portefeuille', es: 'a esta cartera' },
  'Transaction ID': { fr: 'Identifiant de transaction', es: 'ID de transacción' },
  'Transaction type': { fr: 'Type de transaction', es: 'Tipo de transacción' },
  Transport: { fr: 'Transport', es: 'Transporte' },
  'UNFINISHED WALLET': { fr: 'PORTEFEUILLE INACHEVÉ', es: 'CARTERA INCOMPLETA' },
  'Unfreezing does not spend this coin. It only makes it eligible for automatic selection and manual sends.':
    {
      fr: 'Dégeler cette pièce ne la dépense pas. Cela la rend seulement admissible à la sélection automatique et aux envois manuels.',
      es: 'Descongelar esta moneda no la gasta. Solo permite usarla en la selección automática y en envíos manuales.'
    },
  Unlock: { fr: 'Déverrouiller', es: 'Desbloquear' },
  'Use a new BitBox account name': {
    fr: 'Utiliser un nouveau nom de compte BitBox',
    es: 'Usar un nuevo nombre de cuenta BitBox'
  },
  'Verification reference only. Do not fund this address directly; after the wallet is created, use Receive to create a permanently labeled payment request.':
    {
      fr: 'Référence de vérification uniquement. N’alimentez pas cette adresse directement ; après la création du portefeuille, utilisez Recevoir pour créer une demande de paiement avec un libellé permanent.',
      es: 'Solo como referencia de verificación. No envíes fondos directamente a esta dirección; tras crear la cartera, usa Recibir para crear una solicitud de pago con etiqueta permanente.'
    },
  'Verification only. Create payment addresses in Receive.': {
    fr: 'Vérification uniquement. Créez les adresses de paiement dans Recevoir.',
    es: 'Solo para verificación. Crea las direcciones de pago en Recibir.'
  },
  'Verified on hardware': { fr: 'Vérifiée sur le matériel', es: 'Verificada en el dispositivo' },
  'View completed step': { fr: 'Afficher l’étape terminée', es: 'Ver paso completado' },
  'View on mempool.space': { fr: 'Afficher sur mempool.space', es: 'Ver en mempool.space' },
  'View separate receive and change descriptors': {
    fr: 'Afficher séparément les descripteurs de réception et de monnaie',
    es: 'Ver por separado los descriptores de recepción y cambio'
  },
  'Wallet policy': { fr: 'Politique du portefeuille', es: 'Política de la cartera' },
  'with signer': { fr: 'avec le signataire', es: 'con el firmante' },
  'Could not open explorer': {
    fr: 'Impossible d’ouvrir l’explorateur',
    es: 'No se pudo abrir el explorador'
  },
  'Fee increase · replacement': {
    fr: 'Hausse des frais · remplacement',
    es: 'Aumento de comisión · reemplazo'
  },
  'Fee increase replacement': {
    fr: 'Remplacement par hausse des frais',
    es: 'Reemplazo por aumento de comisión'
  },
  'Fee increased': { fr: 'Frais augmentés', es: 'Comisión aumentada' },
  Confirmed: { fr: 'Confirmée', es: 'Confirmada' },
  'Confirmed with the higher fee.': {
    fr: 'Confirmé avec les frais plus élevés.',
    es: 'Confirmado con la comisión más alta.'
  },
  'The original payment confirmed first.': {
    fr: 'Le paiement original a été confirmé en premier.',
    es: 'El pago original se confirmó primero.'
  },
  'Waiting for confirmation.': {
    fr: 'En attente de confirmation.',
    es: 'Esperando confirmación.'
  },
  'View fee increase details': {
    fr: 'Afficher les détails de la hausse des frais',
    es: 'Ver detalles del aumento de comisión'
  },
  'This payment confirmed through a newer transaction with a higher fee.': {
    fr: 'Ce paiement a été confirmé par une nouvelle transaction avec des frais plus élevés.',
    es: 'Este pago se confirmó mediante una nueva transacción con una comisión más alta.'
  },
  'A higher-fee replacement was broadcast, but the original transaction confirmed first.': {
    fr: 'Un remplacement avec des frais plus élevés a été diffusé, mais la transaction originale a été confirmée en premier.',
    es: 'Se transmitió un reemplazo con una comisión más alta, pero la transacción original se confirmó primero.'
  },
  'A higher-fee replacement was broadcast and is awaiting confirmation.': {
    fr: 'Un remplacement avec des frais plus élevés a été diffusé et attend une confirmation.',
    es: 'Se transmitió un reemplazo con una comisión más alta y está esperando confirmación.'
  },
  'Higher-fee replacement': {
    fr: 'Remplacement avec frais plus élevés',
    es: 'Reemplazo con comisión más alta'
  },
  'Did not confirm': { fr: 'Non confirmée', es: 'No se confirmó' },
  Broadcast: { fr: 'Diffusée', es: 'Transmitida' },
  'Transaction history': {
    fr: 'Historique de la transaction',
    es: 'Historial de la transacción'
  },
  'This is the newer transaction. It replaces an earlier version with a higher fee.': {
    fr: 'Ceci est la nouvelle transaction. Elle remplace une version antérieure avec des frais plus élevés.',
    es: 'Esta es la transacción nueva. Reemplaza una versión anterior con una comisión más alta.'
  },
  'A newer transaction replaced this version with a higher fee.': {
    fr: 'Une nouvelle transaction a remplacé cette version avec des frais plus élevés.',
    es: 'Una transacción nueva reemplazó esta versión con una comisión más alta.'
  },
  'Earlier transaction': { fr: 'Transaction antérieure', es: 'Transacción anterior' },
  'This transaction': { fr: 'Cette transaction', es: 'Esta transacción' },
  'Newer transaction': { fr: 'Nouvelle transaction', es: 'Transacción nueva' },
  Replaced: { fr: 'Remplacée', es: 'Reemplazada' },
  Current: { fr: 'Actuelle', es: 'Actual' },
  Replacement: { fr: 'Remplacement', es: 'Reemplazo' },
  'Why are both shown?': {
    fr: 'Pourquoi les deux sont-elles affichées ?',
    es: '¿Por qué se muestran ambas?'
  },
  'Only the newer transaction can confirm. Groot keeps the earlier version as history and excludes it from balance totals.':
    {
      fr: 'Seule la nouvelle transaction peut être confirmée. Groot conserve la version antérieure dans l’historique et l’exclut des totaux du solde.',
      es: 'Solo la transacción nueva puede confirmarse. Groot conserva la versión anterior en el historial y la excluye de los totales del saldo.'
    },
  'The payment is counted once through the confirmed replacement. The earlier version remains only as history.':
    {
      fr: 'Le paiement est compté une seule fois via le remplacement confirmé. La version antérieure reste uniquement dans l’historique.',
      es: 'El pago se cuenta una sola vez mediante el reemplazo confirmado. La versión anterior queda solo en el historial.'
    },
  'The payment is counted once through the original transaction, which confirmed before its replacement.':
    {
      fr: 'Le paiement est compté une seule fois via la transaction originale, confirmée avant son remplacement.',
      es: 'El pago se cuenta una sola vez mediante la transacción original, que se confirmó antes que su reemplazo.'
    },
  'The payment is counted once while the higher-fee replacement awaits confirmation.': {
    fr: 'Le paiement est compté une seule fois pendant que le remplacement avec des frais plus élevés attend une confirmation.',
    es: 'El pago se cuenta una sola vez mientras el reemplazo con una comisión más alta espera confirmación.'
  },
  'Replaced by a fee increase': {
    fr: 'Remplacée par une hausse des frais',
    es: 'Reemplazada por un aumento de comisión'
  },
  Replaces: { fr: 'Remplace', es: 'Reemplaza' },
  'This earlier transaction is retained for history and is not counted in the balance.': {
    fr: 'Cette transaction antérieure est conservée dans l’historique et n’est pas comptée dans le solde.',
    es: 'Esta transacción anterior se conserva en el historial y no se cuenta en el saldo.'
  },
  'This transaction accelerates and replaces the earlier transaction.': {
    fr: 'Cette transaction accélère et remplace la transaction antérieure.',
    es: 'Esta transacción acelera y reemplaza la transacción anterior.'
  },
  'You will need to add the signers again.': {
    fr: 'Vous devrez ajouter à nouveau les signataires.',
    es: 'Tendrás que volver a añadir los firmantes.'
  },
  'prefix. Rust verified that it decodes to the identical Bitcoin output script.': {
    fr: 'comme préfixe. Rust a vérifié qu’il correspond exactement au même script de sortie Bitcoin.',
    es: 'como prefijo. Rust verificó que corresponde exactamente al mismo script de salida Bitcoin.'
  }
} as const satisfies CatalogSection;
