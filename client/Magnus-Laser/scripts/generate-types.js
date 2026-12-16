import { readdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { buildSchema, lexicographicSortSchema } from 'graphql'
import { plugin } from '@graphql-codegen/typescript'

const root = new URL('../../../graphql/', import.meta.url)
const files = (await readdir(root, { recursive: true })).filter((name) => name.endsWith('.graphqls')).sort()
const definitions = await Promise.all(files.map((file) => readFile(new URL(file, root), 'utf8')))
const schema = lexicographicSortSchema(buildSchema(definitions.join('\n')))
const result = await plugin(schema, [], {
    sort: false,
    namingConvention: 'keep',
    maybeValue: 'T | null | undefined',
    scalars: { Time: 'number' },
})
const types = [...(result.prepend ?? []), result.content, ...(result.append ?? [])].join('\n')
const output = fileURLToPath(new URL('../src/graphql/types.ts', import.meta.url))
if (process.argv.includes('--check')) {
    if ((await readFile(output, 'utf8')).replaceAll('\r\n', '\n').trim() !== types.trim()) {
        throw new Error('GraphQL types are out of date. Run npm run generate.')
    }
} else {
    await writeFile(output, types)
}
