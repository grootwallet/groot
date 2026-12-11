import { createHash } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { isAbsolute, join, relative, sep } from 'node:path';

/** Hash the actual source tree, not the checksum of its unpatched registry archive. */
export function vendoredSourceEvidence(directory, repository) {
  const root = realpathSync(repository),
    source = realpathSync(directory);
  const sourcePath = relative(root, source);
  if (
    lstatSync(directory).isSymbolicLink() ||
    !sourcePath ||
    sourcePath === '..' ||
    sourcePath.startsWith(`..${sep}`) ||
    isAbsolute(sourcePath)
  )
    throw new Error('Vendored source must be an ordinary directory inside the repository');
  const files = [],
    licenses = [];
  const visit = (path) => {
    for (const name of readdirSync(path).sort()) {
      const absolute = join(path, name),
        info = lstatSync(absolute);
      if (info.isSymbolicLink()) throw new Error('Vendored source must not contain symlinks');
      if (info.isDirectory()) visit(absolute);
      else if (info.isFile()) {
        const content = readFileSync(absolute),
          filename = relative(source, absolute).split(sep).join('/');
        files.push({
          path: filename,
          bytes: content.length,
          sha256: createHash('sha256').update(content).digest('hex')
        });
        if (
          !filename.includes('/') &&
          /^(?:LICENSE(?:[-._].*)?|COPYING(?:[-._].*)?|COPYRIGHT)$/i.test(filename)
        ) {
          if (!content.toString('utf8').trim() || content.length > 128 * 1024)
            throw new Error('A vendored license file is empty or oversized');
          licenses.push(`${filename}:\n${content.toString('utf8')}`);
        }
      } else throw new Error('Vendored source must contain ordinary files');
    }
  };
  visit(source);
  if (!files.length || !licenses.length)
    throw new Error('Vendored source and license evidence are required');
  return {
    sha256: createHash('sha256').update(JSON.stringify(files)).digest('hex'),
    format: 'path-size-sha256-json-v1',
    path: sourcePath.split(sep).join('/'),
    fileCount: files.length,
    licenseText: licenses.join('\n')
  };
}
