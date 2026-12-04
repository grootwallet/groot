import { describe, expect, it } from 'vitest';
import { spendPolicyCopy, signerRoleCopy } from './locales/send';
import { localCoreErrorCopy } from './locales/settings';
import { readFileSync } from 'node:fs';
import {
  formatConfirmationCount,
  formatInteger,
  formatWalletCount,
  normalizeLocale,
  readPersistedLocale,
  t
} from './i18n';
import { copyCatalog, localizedError, translate } from './i18n-catalog';

describe('locale preferences', () => {
  it('accepts supported regional locales and rejects unsupported ones', () => {
    expect(normalizeLocale('fr-FR')).toBe('fr');
    expect(normalizeLocale('es')).toBe('es');
    expect(normalizeLocale('de-DE')).toBeNull();
  });

  it('prefers the saved locale and safely falls back', () => {
    expect(readPersistedLocale({ getItem: () => 'es' }, 'fr-FR')).toBe('es');
    expect(readPersistedLocale({ getItem: () => null }, 'fr-FR')).toBe('fr');
    expect(readPersistedLocale({ getItem: () => 'invalid' }, 'de-DE')).toBe('en');
  });

  it('uses correct singular and plural confirmation grammar', () => {
    expect(formatConfirmationCount(1, 'en')).toBe('1 confirmation');
    expect(formatConfirmationCount(2, 'en')).toBe('2 confirmations');
    expect(formatConfirmationCount(1, 'fr')).toBe('1 confirmation');
    expect(formatConfirmationCount(2, 'es')).toBe('2 confirmaciones');
  });

  it('pluralizes wallet counts in every supported locale', () => {
    expect(formatWalletCount(1, 'en')).toBe('1 wallet');
    expect(formatWalletCount(2, 'fr')).toBe('2 portefeuilles');
    expect(formatWalletCount(2, 'es')).toBe('2 carteras');
  });

  it('formats large integer values with the selected locale separator', () => {
    expect(formatInteger(149_669, 'en')).toBe('149,669');
    expect(formatInteger(149_669, 'fr')).toBe('149\u202f669');
    expect(formatInteger(149_669, 'es')).toBe('149.669');
  });

  it('translates every app-appearance control', () => {
    expect(t('appAppearance', 'fr')).toBe('Apparence');
    expect(t('theme', 'fr')).toBe('Thème');
    expect(t('light', 'es')).toBe('Claro');
    expect(t('dark', 'es')).toBe('Oscuro');
  });

  it('translates catalog copy and interpolates values without translating user data', () => {
    expect(translate('fr', 'Dismiss')).toBe('Fermer');
    expect(translate('es', 'Try again')).toBe('Intentar de nuevo');
    expect(translate('fr', 'Scanning all USB hardware signers…')).toBe(
      'Recherche de tous les signataires matériels USB…'
    );
    expect(translate('es', 'Scanning all USB hardware signers…')).toBe(
      'Buscando todos los firmantes físicos USB…'
    );
    expect(
      translate(
        'fr',
        'BitBox may request its password again for this new secure connection. Enter it only on BitBox.'
      )
    ).toBe(
      'BitBox peut redemander son mot de passe pour cette nouvelle connexion sécurisée. Saisissez-le uniquement sur BitBox.'
    );
    expect(
      translate(
        'fr',
        'Locked. Start the PIN matrix, then tap the blank cells matching the locations shown on the device.'
      )
    ).toBe(
      'Verrouillé. Démarrez la matrice du PIN, puis touchez les cases vides correspondant aux positions affichées sur l’appareil.'
    );
    expect(translate('es', 'Ready to import the public account key.')).toBe(
      'Listo para importar la clave pública de la cuenta.'
    );
    expect(translate('en', 'Loading…')).toBe('Loading…');
    expect(translate('es', '{blocks} blocks · full block history', { blocks: '149.669' })).toBe(
      '149.669 bloques · historial completo de bloques'
    );
    expect(translate('fr', '{signerName} matches this wallet.', { signerName: 'Mon Ledger' })).toBe(
      'Mon Ledger correspond à ce portefeuille.'
    );
    expect(
      translate(
        'fr',
        'This exact address was shown on and matched by a saved hardware signer. The verification applies only to this address.'
      )
    ).toBe(
      'Cette adresse exacte a été affichée et confirmée par un signataire matériel enregistré. La vérification s’applique uniquement à cette adresse.'
    );
    expect(
      translate(
        'es',
        'This exact address was shown on and matched by a saved hardware signer. The verification applies only to this address.'
      )
    ).toBe(
      'Esta dirección exacta se mostró y se verificó con un firmante físico guardado. La verificación solo se aplica a esta dirección.'
    );
  });

  it('does not leak English native errors into non-English UI', () => {
    expect(localizedError({ code: 'invalid_credential' }, 'es')).toBe('Credencial incorrecta.');
    expect(localizedError({ code: 'hardware_pairing_required' }, 'fr')).toBe(
      'Associez cette BitBox dans BitBoxApp et vérifiez que BitBoxApp peut l’ouvrir. Quittez ensuite complètement BitBoxApp, puis relancez la recherche dans Groot.'
    );
    expect(localizedError({ code: 'hardware_pairing_required' }, 'es')).toBe(
      'Empareja esta BitBox en BitBoxApp y comprueba que BitBoxApp puede abrirla. Después, cierra BitBoxApp por completo y vuelve a buscar en Groot.'
    );
    expect(localizedError({ code: 'hardware_wrong_network' }, 'fr')).toContain(
      'autre réseau Bitcoin'
    );
    expect(localizedError({ code: 'node_syncing' }, 'fr')).toContain(
      'Bitcoin Core est encore en cours de synchronisation'
    );
    expect(localizedError({ code: 'node_history_unavailable' }, 'es')).toContain(
      'ya no conserva los bloques necesarios'
    );
    expect(localizedError({ code: 'network_unavailable' }, 'fr')).toBe(
      'Bitcoin Core est indisponible. Vérifiez la connexion dans Réglages.'
    );
    expect(localizedError({ code: 'network_unavailable' }, 'es')).toBe(
      'Bitcoin Core no está disponible. Comprueba la conexión en Ajustes.'
    );
    expect(localizedError(new Error('Uncatalogued native detail'), 'fr')).toBe(
      'Une erreur est survenue. Réessayez.'
    );
  });

  it('does not expose internal RPC details in English error surfaces', () => {
    expect(
      localizedError(
        { code: 'network_unavailable', message: 'JSON-RPC transport exposed private detail' },
        'en'
      )
    ).toBe('Bitcoin Core is unavailable. Check the connection in Settings.');
    expect(
      localizedError(
        { code: 'internal_error', message: 'JSON-RPC transport exposed private detail' },
        'en',
        'Wallet sync failed.'
      )
    ).toBe('Wallet sync failed.');
  });

  it('uses a complete English sentence for rejected payment QR codes', () => {
    expect(
      localizedError(
        { code: 'invalid_payment_request', message: 'the QR code is not a valid Bitcoin address' },
        'en'
      )
    ).toBe('This QR code is not a valid Bitcoin payment request for this network.');
  });

  it('translates every send progress step', () => {
    expect(
      ['Intent', 'Amount & fee', 'Review & sign'].map((step) => translate('fr', step))
    ).toEqual(['Intention', 'Montant et frais', 'Vérifier et signer']);
    expect(
      ['Intent', 'Amount & fee', 'Review & sign'].map((step) => translate('es', step))
    ).toEqual(['Intención', 'Importe y comisión', 'Revisar y firmar']);
  });

  it('translates security and privacy tooltip copy', () => {
    expect(
      translate(
        'fr',
        'This app PIN protects local Groot data only. It is not a hardware-signer passphrase and is not part of a signer seed backup.'
      )
    ).toBe(
      'Ce code PIN protège uniquement les données locales de Groot. Ce n’est pas une phrase secrète de signataire matériel et il ne fait pas partie de la sauvegarde de la graine d’un signataire.'
    );
    expect(
      translate('es', 'The labels inherited from this coin’s receive address or funding inputs.')
    ).toBe(
      'Las etiquetas heredadas de la dirección de recepción de esta moneda o de sus entradas de financiación.'
    );
    expect(translate('fr', 'More information')).toBe('Plus d’informations');
  });

  it('keeps per-coin spending-path guidance specific in every language', () => {
    expect(
      translate(
        'fr',
        'Delayed spending paths become available separately for each coin. The primary path remains available.'
      )
    ).toBe(
      'Les chemins de dépense différés deviennent disponibles séparément pour chaque pièce. Le chemin principal reste disponible.'
    );
    expect(
      translate(
        'es',
        'Recovery-key access becomes available separately for each coin. Your normal keys keep working.'
      )
    ).toBe(
      'El acceso con la clave de recuperación se habilita por separado para cada moneda. Tus claves normales siguen funcionando.'
    );
    expect(
      translate(
        'fr',
        'Heir access becomes available separately for each coin. Your normal keys keep working.'
      )
    ).toBe(
      'L’accès de l’héritier devient disponible séparément pour chaque pièce. Vos clés normales continuent de fonctionner.'
    );
    expect(translate('fr', 'Who can sign')).toBe('Qui peut signer');
    expect(translate('es', 'Who can sign')).toBe('Quién puede firmar');
  });

  it('provides non-empty French and Spanish copy for every catalog entry', () => {
    expect(Object.keys(copyCatalog).length).toBeGreaterThan(800);
    for (const translation of Object.values(copyCatalog)) {
      expect(translation.fr.trim()).not.toBe('');
      expect(translation.es.trim()).not.toBe('');
    }
  });
});

describe('native spend policy errors', () => {
  it('preserves specific native policy guidance in every language', () => {
    const native = readFileSync('src-tauri/src/wallet/error_translation.rs', 'utf8');
    for (const [message, translations] of Object.entries(spendPolicyCopy)) {
      expect(native).toContain(JSON.stringify(message));
      const error = Object.assign(new Error(message), { code: 'invalid_amount' });
      expect(localizedError(error, 'en')).toBe(message);
      expect(localizedError(error, 'fr')).toBe(translations.fr);
      expect(localizedError(error, 'es')).toBe(translations.es);
    }
  });

  it('keeps unknown native amount messages behind the localized category fallback', () => {
    const error = Object.assign(new Error('untrusted details'), { code: 'invalid_amount' });
    expect(localizedError(error, 'fr')).not.toContain('untrusted details');
    expect(localizedError(error, 'es')).not.toContain('untrusted details');
  });
});

it('preserves only allowlisted native signer-role guidance', () => {
  const native = readFileSync('src-tauri/src/wallet/multisig_proposal_commands.rs', 'utf8');
  for (const [message, translations] of Object.entries(signerRoleCopy)) {
    expect(native).toContain(JSON.stringify(message));
    const error = Object.assign(new Error(message), { code: 'insufficient_signatures' });
    expect(localizedError(error, 'en')).toBe(message);
    expect(localizedError(error, 'fr')).toBe(translations.fr);
    expect(localizedError(error, 'es')).toBe(translations.es);
  }
  const unknown = Object.assign(new Error('untrusted role text'), {
    code: 'insufficient_signatures'
  });
  expect(localizedError(unknown, 'fr')).not.toContain('untrusted role text');
});

describe('local Testnet4 authentication guidance', () => {
  it('keeps the exact safe native instructions in all three languages', () => {
    for (const [message, translations] of Object.entries(localCoreErrorCopy)) {
      const code = message.startsWith('Groot cannot read')
        ? 'network_unavailable'
        : 'invalid_node_config';
      const error = Object.assign(new Error(message), { code });
      expect(localizedError(error, 'en')).toBe(message);
      expect(localizedError(error, 'fr')).toBe(translations.fr);
      expect(localizedError(error, 'es')).toBe(translations.es);
    }
  });

  it('retains generic categories for unrecognized or extended native details', () => {
    const message = Object.keys(localCoreErrorCopy)[0] + ' private file details';
    const error = Object.assign(new Error(message), { code: 'network_unavailable' });
    for (const locale of ['en', 'fr', 'es'] as const) {
      expect(localizedError(error, locale)).not.toContain('private file details');
    }
    const invalid = Object.assign(new Error('private file details'), {
      code: 'invalid_node_config'
    });
    expect(localizedError(invalid, 'fr')).not.toContain('private file details');
    expect(localizedError(invalid, 'es')).not.toContain('private file details');
  });
});
