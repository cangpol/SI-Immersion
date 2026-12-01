export function bacaEnv(): Record<string, string | undefined>;
export function perlu(env: Record<string, string | undefined>, nama: string): string;
export function psql(db: string, args: string[], input?: string | Buffer): string;
export function kosongkanBucket(bucket: string): void;
