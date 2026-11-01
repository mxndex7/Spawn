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
  /** Instalado, mas o Windows precisa reiniciar para concluir. */
  reboot_required?: boolean;
  /** Última linha de saída do instalador (evento `install-log`); só existe no frontend. */
  log?: string;
}

export interface InstallLogEvent {
  id: string;
  line: string;
}

/** App de um perfil já combinado com o catálogo (resposta de `load_profile`). */
export interface AppResolvido {
  id: string;
  nome: string;
  winget_id: string;
  choco_id: string | null;
  /** Id que não existe no catálogo; os dados vieram do próprio perfil. */
  customizado: boolean;
}

export interface PerfilCarregado {
  nome: string;
  criado_em: string;
  apps: AppResolvido[];
}

/** O que a linha de comando pediu (`get_startup`). */
export interface InfoInicial {
  perfil: PerfilCarregado | null;
  auto: boolean;
}

/** Resultado de `search_winget`. */
export interface ResultadoBusca {
  id: string;
  nome: string;
  versao: string;
  fonte: string;
}

/** Resposta dos comandos que abrem um diálogo no backend: cancelar não é erro. */
export type Desfecho<T> = { estado: "cancelado" } | { estado: "concluido"; valor: T };

export interface ResumoDaExportacao {
  caminho: string;
  total: number;
}
