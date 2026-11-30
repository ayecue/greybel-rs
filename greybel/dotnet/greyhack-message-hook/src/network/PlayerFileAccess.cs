using GreyHackMessageHook.Protocol;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Reads and deletes files of the player's computer on the single-player server, as Greybel's asset uploads
    /// need; these bypass file permissions like the hook's builds do. In multiplayer the files are on a server the
    /// player doesn't run, so both are refused.
    /// </summary>
    public static class PlayerFileAccess
    {
        public static FileContentRpc Read(PlayerClient client, string path)
        {
            ServerAccess.Require();

            Computer computer = FindComputer(client);
            FileSystem.Fichero file = computer
                ?.GetFileSystem()
                .GetFichero(path, includeSymLinks: false);

            if (file == null || file.IsFolder())
            {
                return new FileContentRpc(path, false, "");
            }

            return new FileContentRpc(path, true, ((FileSystem.Archivo)file).GetContenido());
        }

        public static DeletedFileRpc Delete(PlayerClient client, string path)
        {
            ServerAccess.Require();

            Computer computer = FindComputer(client);

            if (computer == null)
            {
                return new DeletedFileRpc(path, "the player's computer isn't available");
            }

            FileSystem.Fichero file = computer
                .GetFileSystem()
                .GetFichero(path, includeSymLinks: false);
            FileSystem.Carpeta parent = file?.GetParent();

            if (file == null || parent == null)
            {
                return new DeletedFileRpc(path, "");
            }

            if (!computer.GetFileSystem().RemoveFichero(file, parent.GetRuta()))
            {
                return new DeletedFileRpc(path, "Grey Hack didn't delete the file");
            }

            Database.Singleton.SyncFileSystemDB(computer, onlyFileSystem: true);

            return new DeletedFileRpc(path, "");
        }

        private static Computer FindComputer(PlayerClient client)
        {
            return ServerMap.Singleton?.GetRemoteComputer(client.player.pc.GetID());
        }
    }
}
