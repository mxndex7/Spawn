export interface AppEntry {
  id: string;
  nome: string;
  descricao?: string;
  winget_id: string;
  choco_id?: string;
  /** Ícone de marca revisado: `si:<slug>` ou `logos:<nome>` (src/assets/icones). Ausente = glifo da categoria. */
  icone?: string;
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

/** App lido das chaves Uninstall do registro (`list_installed_apps`). */
export interface AppInstalado {
  /** `<raiz>:<subchave>`, ex.: `hklm64:7-Zip`. */
  id: string;
  raiz: "hklm64" | "hklm32" | "hkcu";
  chave: string;
  caminho_registro: string;
  nome: string;
  versao: string | null;
  publisher: string | null;
  install_location: string | null;
  uninstall_string: string | null;
  quiet_uninstall_string: string | null;
  escopo: "maquina" | "usuario";
  arquitetura: "x64" | "x86" | null;
  tamanho_kb: number | null;
  /** Motivo da proteção; `null` = não protegido. */
  protegido: string | null;
  duplicatas: string[];
}

/** Evento `uninstall-step`: uma etapa do fluxo de desinstalação. */
export interface EtapaDesinstalacao {
  etapa: "validacao" | "runtime" | "bcu" | "pre_checagem" | "ponto" | "bcu_aberto" | "execucao" | "verificacao";
  estado: "andamento" | "ok" | "falha" | "pulado";
  mensagem: string;
}

/** Como o BCU desinstala: janela filtrada (com revisão de restos) ou console direto (`/U /Q`, sem limpar restos). */
export type ModoDesinstalacao = "janela" | "direto";

/** Evento `uninstall-log`: última linha útil do BCU no modo direto. */
export interface LinhaDesinstalacao {
  line: string;
}

/** Evento `uninstall-progress`: resultado conferido no registro, no padrão do `install-progress`. */
export interface ProgressoDesinstalacao {
  id: string;
  name: string;
  status: "removed" | "remaining";
  index: number;
  total: number;
}

export interface AppDoPlano {
  id: string;
  nome: string;
  nome_no_bcu: string | null;
  forcado: boolean;
}

export interface PreparoDesinstalacao {
  dry_run: boolean;
  apps: AppDoPlano[];
  pasta_bcu: string;
  download_pendente: string | null;
  pre_checagem: string | null;
  /** Linhas de comando exatas, na ordem em que rodam. */
  comandos: string[];
  modo: ModoDesinstalacao;
  bcul: string;
  log: string;
}

export type RespostaPreparo =
  | { estado: "pronto"; preparo: PreparoDesinstalacao }
  | { estado: "runtime_ausente"; mensagem: string; log: string };

export interface ResultadoDesinstalacao {
  id: string;
  nome: string;
  removido: boolean;
}

export type RespostaExecucao =
  | { estado: "ponto_nao_criado"; motivo: string }
  | { estado: "concluido"; resultados: ResultadoDesinstalacao[]; log: string };
