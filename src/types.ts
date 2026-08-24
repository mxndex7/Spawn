export interface AppEntry {
  id: string;
  nome: string;
  descricao?: string;
  winget_id: string;
  choco_id?: string;
}

export interface Categoria {
  nome: string;
  cor: string;
  apps: AppEntry[];
}

export interface Catalogo {
  categorias: Categoria[];
}

export type InstallStatus = "installing" | "success" | "failed" | "skipped";

export interface InstallProgressEvent {
  id: string;
  name: string;
  status: InstallStatus;
  message?: string;
  index: number;
  total: number;
  engine?: "winget" | "choco";
}
