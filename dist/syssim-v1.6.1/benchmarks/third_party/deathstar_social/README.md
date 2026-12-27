# SocialNetwork compose-post experiment

Use a disposable local [DeathStarBench SocialNetwork](https://github.com/delimitrou/DeathStarBench/tree/master/socialNetwork) deployment. The benchmark creates real posts. Follow upstream prerequisites, then from the upstream socialNetwork directory run

    docker compose up -d
    python3 scripts/init_social_graph.py --graph=socfb-Reed98

From this directory with SysSim on PATH, check the endpoint and run the model and experiment.

    curl -f --data-binary @compose.form http://127.0.0.1:8080/wrk2-api/post/compose
    syssim check social.infra --profile social.prof compose_post.op
    syssim run social.infra --profile social.prof compose_post.op
    syssim blind-test social.infra --profile social.prof compose_post.op --target-url http://127.0.0.1:8080/wrk2-api/post/compose --form-file compose.form --low-rps 10,20,30 --high-rps 100 --max-rps 1000 --step-rps 25 --repeats 10 --json social.json --md social.md

The form follows the [upstream load generator](https://github.com/delimitrou/DeathStarBench/blob/master/socialNetwork/wrk2/scripts/social-network/compose-post.lua) with a fixed author and no media. Confirm the registered username before scoring. The unmodified endpoint needs no admin hooks. This command measures normal traffic and capacity only. If the ceiling fails to bracket capacity, the experiment is invalid. Do not infer a match from a censored result.

This is a reduced, estimated model. The C++ catalog entry approximates Thrift. Synchronous steps serialize the fan-out and split the calibrated residual CPU evenly. Real deployment placement, graph size, background work and asynchronous timelines may change the result. No upstream performance claim is included.
