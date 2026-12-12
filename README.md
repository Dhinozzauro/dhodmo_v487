# dhodmo_v487

Distribuição privada da bancada **Unified v487** de 12/12/2026. O jogo e os três serviços rodam juntos no Windows, em 127.0.0.1. O GitHub guarda os arquivos da versão.

## Instalar e jogar

1. No Windows x64, tenha Python 3.11 ou mais recente com Tcl/Tk e `python` no PATH, 7-Zip para Windows e cerca de 25 GB livres. Use uma pasta local curta, como `C:\Unified`.
2. Na [versão privada Unified](https://github.com/Dhinozzauro/dhodmo_v487/releases/tag/unified-2026.12.12), baixe **Unified-Iniciar.zip** e as **oito** partes de `Unified-Cliente.7z.001` a `Unified-Cliente.7z.008`. Mantenha os nomes originais. Os dois arquivos “Source code” gerados pelo GitHub são opcionais.
3. Extraia o conteúdo de **Unified-Iniciar.zip**. Deixe as oito partes juntas ao lado de **Iniciar.cmd** ou na pasta imediatamente acima dele.
4. Abra **Iniciar.cmd**. Na primeira vez, o instalador confere os volumes, extrai o cliente e pede um usuário e uma senha exclusivos para o teste local. A senha fica em texto no save de desenvolvimento. Guarde-a para entrar no jogo.
5. No painel, escolha **Iniciar serviços**. Aguarde conta, personagem e mundo ficarem no ar. Clique em **Abrir cliente de testes**, entre com a conta que criou e crie o Tamer.
6. Ao terminar, feche o jogo antes de clicar em **Parar serviços**. Para voltar, abra **Iniciar.cmd** novamente.

O primeiro acesso usa um mundo limpo com mapas, monstros, portais e catálogos da bancada. O progresso fica em `local/test-store/world.json`. Use **Backup do save** antes de testar alterações. Mantenha a pasta `local` apenas no seu computador.

## Se algo impedir a abertura

- **Portas ocupadas** — as portas locais 7029, 7050 e 7607 precisam estar disponíveis. Feche a outra bancada pelo painel dela antes de usar esta instalação.
- **Parte ausente ou inválida** — baixe novamente o arquivo indicado e confira o nome. A extração só é concluída depois da verificação de integridade.
- **Falha ao iniciar** — consulte os registros locais em `local/sessions`. Os botões de consulta do painel filtram campos sensíveis.

## Conteúdo e validação

O cliente distribuído é o executável de teste EvoUnit 48 com o Pack03 Unified e as dependências da bancada. SHA-256 do executável `1038cd8a8e364df5b374b617611b67802a2670873ea67503c7d189511a341e15`. Os hashes das partes e dos arquivos principais estão em [config/cliente.json](config/cliente.json).

O servidor Rust deriva da cópia local ODMO em `bd81896`. O painel usa o diretório da instalação para localizar os catálogos via `ODMO_ASSET_ROOT`. O pacote inclui os executáveis para Windows. Para recompilar, use Rust estável com as ferramentas MSVC e rode `cargo build --release --locked` dentro de `server`. Consulte a [licença do servidor](server/LICENSE.txt).

Na verificação de 12/12, uma instalação separada extraiu 6.357 arquivos. Um cliente TCP de teste autenticou uma conta temporária, criou um Tamer, entrou no mapa 105 e reencontrou o Tamer após reiniciar os serviços. A renderização do mapa nessa instalação ainda requer confirmação pelo jogador.
