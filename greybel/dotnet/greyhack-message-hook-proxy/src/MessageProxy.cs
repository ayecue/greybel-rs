#nullable enable
using System;
using System.Collections.Generic;
using System.Net;
using Duplex;
using GreyHackMessageHook.Protocol;

namespace GreyHackMessageHook;

public sealed class MessageProxy : IDisposable
{
    private readonly IGame game;
    private readonly IProxyLog log;
    private readonly object gate = new object();
    private readonly Hub hub = new Hub();
    private readonly List<MessageHookChannel> channels = new List<MessageHookChannel>();
    private TcpProvider? provider;

    public MessageProxy(IGame game, IProxyLog log)
    {
        this.game = game;
        this.log = log;
    }

    public IPEndPoint Endpoint =>
        (provider ?? throw new InvalidOperationException("the proxy isn't started")).Endpoint;

    public void Start(IPEndPoint endpoint)
    {
        lock (gate)
        {
            if (provider != null)
            {
                throw new InvalidOperationException("the proxy is already started");
            }
            provider = new TcpProvider(hub, endpoint, Accept);
            hub.Start("greybel proxy hub");
            provider.Start();
        }
        log.LogInfo("Proxy - listening on " + Endpoint);
    }

    public void Publish(Message message)
    {
        if (provider == null)
        {
            return;
        }
        hub.Post(() =>
        {
            foreach (MessageHookChannel channel in channels)
            {
                try
                {
                    channel.Send(message);
                }
                catch (ChannelException error)
                {
                    // A client of an older protocol minor version doesn't receive newer messages.
                    if (error.Kind != ChannelExceptionKind.Unavailable)
                    {
                        log.LogInfo(
                            "Proxy - "
                                + message.GetMessageType().Name
                                + " isn't sent: "
                                + error.Message
                        );
                    }
                }
            }
        });
    }

    private void Accept(StreamDriver driver)
    {
        var router = new GameRouter(this);
        var channel = new MessageHookChannel(driver.Transport, router);
        channels.Add(channel);
        channel.OnClose += reason =>
        {
            channels.Remove(channel);
            log.LogInfo("Proxy - a channel closed as " + reason);
            router.DisposeBuilds();
        };
    }

    private void Receive(Message message)
    {
        try
        {
            game.Send(message);
        }
        catch (Exception error)
        {
            log.LogError(error);
        }
    }

    public void Dispose()
    {
        lock (gate)
        {
            if (provider == null)
            {
                return;
            }
            provider.Dispose();
            hub.Post(() =>
            {
                foreach (MessageHookChannel channel in channels.ToArray())
                {
                    channel.Close();
                }
                hub.Stop();
            });
        }
        log.LogInfo("Proxy - stopped");
    }

    /// <summary>
    /// Forwards a channel's messages to the game and records the builds it created and hasn't disposed, which
    /// <see cref="DisposeBuilds"/> disposes once the channel closes.
    /// </summary>
    private sealed class GameRouter : MessageHookRouter
    {
        private readonly MessageProxy proxy;
        private readonly HashSet<string> builds = new HashSet<string>();

        public GameRouter(MessageProxy proxy)
        {
            this.proxy = proxy;
        }

        public override void Notify(Message message)
        {
            switch (message)
            {
                case CreateBuildRpc create:
                    builds.Add(create.BuildId);
                    break;
                case DisposeBuildRpc dispose:
                    builds.Remove(dispose.BuildId);
                    break;
            }
            proxy.Receive(message);
        }

        public void DisposeBuilds()
        {
            foreach (string build in builds)
            {
                proxy.log.LogInfo("Proxy - disposing build " + build + " of the closed channel");
                proxy.Receive(new DisposeBuildRpc(build));
            }
            builds.Clear();
        }
    }
}
