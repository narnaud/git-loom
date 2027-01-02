# Changelog

## [1.5.0](https://github.com/narnaud/git-loom/compare/v1.4.0...v1.5.0) (2027-01-02)


### Features ✨

* **diff:** compare a branch with what is pushed of it ([58de27c](https://github.com/narnaud/git-loom/commit/58de27cc1e3b59fdb409771e2f0fe8f006205a7c)) by @narnaud
* **diff:** compare with the last patch set on Gerrit ([1dd1925](https://github.com/narnaud/git-loom/commit/1dd1925d6a2b96c3ed9942582b4c9d76d88ebe61)) by @narnaud, refs [#591](https://github.com/narnaud/git-loom/issues/591)
* **gui:** go to another worktree from the bar ([1ee6b7b](https://github.com/narnaud/git-loom/commit/1ee6b7be30d19a29cb6a776c834ced62de2395be)) by @narnaud
* **gui:** open another repository, from a start page or the bar ([8a61e7f](https://github.com/narnaud/git-loom/commit/8a61e7f5d4cbf9e10641eae6208ded307ccc9795)) by @narnaud
* **gui:** switch the inspector between the full and the remote diff ([1c7748f](https://github.com/narnaud/git-loom/commit/1c7748f630568c02558997e6b5cbdfeabec290ae)) by @narnaud
* **merge:** merge a GitHub pull request with --pr ([9bf3602](https://github.com/narnaud/git-loom/commit/9bf36022c5cfb8e7c154f5c6d3220a34f54d476a)) by @narnaud
* **merge:** merge GitLab merge requests and Gerrit changes with --pr ([989319e](https://github.com/narnaud/git-loom/commit/989319e32ed28f6cb0c05d4ad70eda6a20e7623d)) by @narnaud
* **tui:** drag the pane border to resize ([66d1bb4](https://github.com/narnaud/git-loom/commit/66d1bb45f8bfc4a7649ae1ff5a927dc7f07f4d8c)) by @jangmarker
* **tui:** mark the pane border with a grip ([f71aa99](https://github.com/narnaud/git-loom/commit/f71aa9921a459be7913dc1215bef1bb399fa8ba4)) by @jangmarker
* **tui:** scroll the diff sideways with the wheel ([99a672a](https://github.com/narnaud/git-loom/commit/99a672a7a290754c09f9711c1fd42440bfac5638)) by @jangmarker
* **tui:** show what changed since the push in the diff pane ([486069f](https://github.com/narnaud/git-loom/commit/486069f7610be09301d26cde84c9b01f70db5f07)) by @narnaud


### Bug Fixes 🐞

* **abort:** do not claim a restore when git already ended the operation ([3a2d030](https://github.com/narnaud/git-loom/commit/3a2d0306371b9cd79bec7ac4c262000a683dcf8b)) by @narnaud
* **commit:** explain a refused branch without weave terms ([fb5a250](https://github.com/narnaud/git-loom/commit/fb5a250bc3209fb3540c7084782e70ca4c66d02f)) by @narnaud
* **commit:** keep a commit made to a branch that landed upstream ([312cdaf](https://github.com/narnaud/git-loom/commit/312cdaf50dac2cfbb5014289199ed94c46e98092)) by @narnaud
* **commit:** refuse a branch that cannot take the commit ([5c6f7d8](https://github.com/narnaud/git-loom/commit/5c6f7d8ec5ba01ab3a0b11e44fb855d2dbcda2d5)) by @whoopsmith
* **deps:** bump openssl-sys to 0.9.118 to build with OpenSSL 4 ([2b25804](https://github.com/narnaud/git-loom/commit/2b2580402d2023f9b80a7ccc377c742fbecddefb)) by @frankosterfeld
* **merge:** refuse a branch built on a woven one ([9cf0919](https://github.com/narnaud/git-loom/commit/9cf091923fe6f4ea77160650e2bc8ffe69d32e79)) by @narnaud
* **push:** leave out a branch that sits on the base ([2bfd230](https://github.com/narnaud/git-loom/commit/2bfd23074d25adb1ea443b24fbef1cb4d46ca942)) by @whoopsmith
* **push:** send GitLab no push options for an unchanged branch ([9a0029b](https://github.com/narnaud/git-loom/commit/9a0029b46c45b9d417e9b3f2c0ec9cd692d88642)) by @narnaud
* **swap:** keep both commits in the lower branch of a stack ([de5af0f](https://github.com/narnaud/git-loom/commit/de5af0fd34f6b795f9ac844b1ce978a92ccdff89)) by @whoopsmith
* **tui:** keep a diff wheel scroll to one axis ([2256872](https://github.com/narnaud/git-loom/commit/2256872cfbca0fb10a3c9870e4076409ea2b71cf)) by @jangmarker
* **update:** keep the staged version of a new file edited since ([05a75cb](https://github.com/narnaud/git-loom/commit/05a75cb2fa78e22562023acc8eb506fa3413925f)) by @whoopsmith
* **update:** skip a merged or gone branch that moved since it was listed ([aeb0030](https://github.com/narnaud/git-loom/commit/aeb0030673338ac5fb4b547dea519157608faf44)) by @whoopsmith
* **worktree:** count a branch another worktree's rebase updates as checked out ([a6a60b8](https://github.com/narnaud/git-loom/commit/a6a60b88ef6f28d3be43c39dc0eadd340bece8af)) by @narnaud
* **worktree:** drop a worktree holding submodules ([1f5de85](https://github.com/narnaud/git-loom/commit/1f5de858030ced2a7d8938c04a2930049e252de6)) by @narnaud


### Performance Improvements ⚡

* **staging:** ask git for the status only when a patch creates a file ([32d26b4](https://github.com/narnaud/git-loom/commit/32d26b473681fa2b3dad4d494f461160af49e071)) by @narnaud


### Changes

* **tui:** clamp the split in one place ([9fd2fde](https://github.com/narnaud/git-loom/commit/9fd2fdeda67838f0178591ecf33c7e25162353e8)) by @jangmarker


### Other

* **claude:** add an effort-vs-gain skill, applied by code-reviewer ([1ce218d](https://github.com/narnaud/git-loom/commit/1ce218da75a115ff38d58cffcb80489b9da95901)) by @narnaud
* **claude:** Add notes about documenting raw git usage ([32acab7](https://github.com/narnaud/git-loom/commit/32acab7c84a4cca1a5ff3e1b73d9917ac3a7ca1f)) by @narnaud
* **deps:** bump chrono from 0.4.45 to 0.4.46 ([53f841e](https://github.com/narnaud/git-loom/commit/53f841e6368c018fa7d66ceefa10f4a3a98a15e7)) by @dependabot[bot]
* **deps:** bump serde from 1.0.229 to 1.0.230 ([77125b5](https://github.com/narnaud/git-loom/commit/77125b554c75a1c6ddbef513e77cb36665319052)) by @dependabot[bot]

## [1.4.0](https://github.com/narnaud/git-loom/compare/v1.3.0...v1.4.0) (2026-12-13)


### Features ✨

* **gui:** list the gui command and ship the window in every release ([1d72634](https://github.com/narnaud/git-loom/commit/1d72634b133187946439d885a9a5f9af6d79e662)) by @narnaud
* **gui:** pick the layout of the window with --layout ([e1d33ba](https://github.com/narnaud/git-loom/commit/e1d33ba6582d814fbce67245cc4922e680f3a953)) by @mkrus
* **gui:** stack the hunk picker ([b5106b3](https://github.com/narnaud/git-loom/commit/b5106b387ebf344da2899788b9d1ffe4496de814)) by @mkrus
* **gui:** stack the panes of the window on Ctrl-L ([25daabb](https://github.com/narnaud/git-loom/commit/25daabba02402ed46a9efd51426ea3dd2bb864fa)) by @mkrus
* **tui:** stack the panes of the hunk selector ([de0a60a](https://github.com/narnaud/git-loom/commit/de0a60a780fc96bbd17c3f8ed33948f9bd0fa282)) by @mkrus
* **tui:** stack the panes of the tree view ([ec4f5e0](https://github.com/narnaud/git-loom/commit/ec4f5e053808c182282d29c8fc18c281f7252444)) by @mkrus


### Bug Fixes 🐞

* **drop:** only delete the ref when a co-located branch is dropped ([b7d9a79](https://github.com/narnaud/git-loom/commit/b7d9a793bd91745fef0a9321a41dce651b362d83)) by @narnaud
* **push:** count only the PRs a stack extension adds ([01118f5](https://github.com/narnaud/git-loom/commit/01118f5a7a2697fa068ec8607e0b4b57a128a73e)) by @whoopsmith
* **tui:** keep the layout a failed hunk selector left ([2d30956](https://github.com/narnaud/git-loom/commit/2d309566a00b181ca01f17d6982c547d949d03f7)) by @mkrus
* **tui:** line an untracked file's path up with the others ([f2aff4e](https://github.com/narnaud/git-loom/commit/f2aff4e171395e2860944f63004466eeb9a0963d)) by @narnaud
* **weave:** keep the rebase base label when a branch is named onto ([7aef7f0](https://github.com/narnaud/git-loom/commit/7aef7f09f3ecec8caa4c9899ff82d3d1d257247c)) by @whoopsmith
* **worktree:** count a branch another worktree is rebasing or bisecting as checked out ([42980a9](https://github.com/narnaud/git-loom/commit/42980a9aa375dfc05ee67ee132560c19c87305e1)) by @whoopsmith


### Performance Improvements ⚡

* **weave:** spawn git three times less per weave rebase ([0012904](https://github.com/narnaud/git-loom/commit/001290480fe5abfdc450fa47024bc54943b90e00)) by @narnaud


### Documentation

* shorten the layout sections of the specs ([88523d7](https://github.com/narnaud/git-loom/commit/88523d7af365115744c2f6272851cce4fd9ce4cc)) by @narnaud
* **skill:** trigger on short IDs such as wir or gh ([21aaa93](https://github.com/narnaud/git-loom/commit/21aaa93d4d395ae9b5398c947dcbd69189d52353)) by @narnaud
* **spec:** settle the layout across selectors and divider sizes ([0c87a68](https://github.com/narnaud/git-loom/commit/0c87a68ce13687e90970e5787aaaff37680c12dc)) by @mkrus
* **spec:** stacked pane layout for loom tui and git-loom-gui ([5f6aafe](https://github.com/narnaud/git-loom/commit/5f6aafe10d9cb3d77ab938e145dfa79b6815cd35)) by @mkrus
* **spec:** the stacked arrangement of the GUI panes (design A) ([8d56ce7](https://github.com/narnaud/git-loom/commit/8d56ce7b8945ca004d0a4abef2320be82557e49c)) by @mkrus
* stacked pane layout ([cd52f29](https://github.com/narnaud/git-loom/commit/cd52f29f75ac66fb236c01af42a1e43df45047b2)) by @mkrus
* state each layout rule once and name the values of --layout ([728bab3](https://github.com/narnaud/git-loom/commit/728bab38d4b90a7129d272cbcf279ac6e70526a6)) by @mkrus


### Changes

* **fold:** write fold's success texts once ([0bf52b7](https://github.com/narnaud/git-loom/commit/0bf52b7251dd7fbaaf8be44f0df5a65befc64a14)) by @narnaud
* **remote:** unit `RemoteType` with one value/name table ([5c2394a](https://github.com/narnaud/git-loom/commit/5c2394af6ce3485b50c3c2689adce823f7458c50)) by @narnaud
* small local dedups, one batch ([a2f67f0](https://github.com/narnaud/git-loom/commit/a2f67f05dbd692c1f07566cff33b2b2702ba5c51)) by @narnaud
* **staging:** build a picker's placeholder entry in one place ([2ee306b](https://github.com/narnaud/git-loom/commit/2ee306b2fac77930959399bd3c1e6616ad809bc3)) by @narnaud
* **weave:** find a commit through `locate` alone ([c5ef783](https://github.com/narnaud/git-loom/commit/c5ef783563428c01c40ab0223db838884fd0d8b9)) by @narnaud


### Tests

* **integration:** expect fish's completions in alphabetical order ([73a098a](https://github.com/narnaud/git-loom/commit/73a098a770785556cd47b506a9d346bbfbc94b9c)) by @narnaud
* **integration:** follow the suite conventions in test_layout.sh ([bc20836](https://github.com/narnaud/git-loom/commit/bc20836a808ed4c1c4c43945fa5dd379abb953b7)) by @mkrus
* pin the layout keys so a global config changes no test ([2da06d4](https://github.com/narnaud/git-loom/commit/2da06d40047ad2106f2bf14ae7af4ec8a8b7b24b)) by @mkrus
* stop corrupting the config under an open repository ([9c54298](https://github.com/narnaud/git-loom/commit/9c54298c38f50eccd3bb3e370be33fd37e370de3)) by @narnaud


### Other

* **deps:** bump anyhow from 1.0.104 to 1.0.105 ([7698e64](https://github.com/narnaud/git-loom/commit/7698e641dc2bd89f26a7f64632ad291c41fccbb3)) by @dependabot[bot]
* **deps:** bump clap from 4.6.9 to 4.6.10 ([819c7de](https://github.com/narnaud/git-loom/commit/819c7defb358cb59b1663534cc17075cace99818)) by @dependabot[bot]
* **deps:** bump serde_json from 1.0.154 to 1.0.157 ([a7f881c](https://github.com/narnaud/git-loom/commit/a7f881c8bf072beeb54a2a8f27ee52e5b8007a37)) by @dependabot[bot]
* **deps:** lock bindgen to syn 3 and prettyplease 0.3 ([3a95193](https://github.com/narnaud/git-loom/commit/3a95193059869fc53b2057d71a420c8517630a03)) by @narnaud

## [1.3.0](https://github.com/narnaud/git-loom/compare/v1.2.0...v1.3.0) (2026-12-02)


### Features ✨

* **gui:** add git-loom-gui, a window opening on the repository ([7fc85db](https://github.com/narnaud/git-loom/commit/7fc85dbcad496a5b63929a3c98994c31d512191f)) by @narnaud
* **gui:** ask for messages and names in dialogs of the window's own ([2c94f6b](https://github.com/narnaud/git-loom/commit/2c94f6b5b34ec6486e1f347f3cc2aded0c20c69e)) by @narnaud
* **gui:** commit every local change with no file selected ([25e467c](https://github.com/narnaud/git-loom/commit/25e467c81a43bf1b7accee454b5b0181f1200ac1)) by @narnaud
* **gui:** commit or absorb the local changes selected from buttons ([8cb2128](https://github.com/narnaud/git-loom/commit/8cb21288013b2442498c5066c44b79753e9dfce3)) by @narnaud
* **gui:** commit the hunks picked of the local changes ([79e0274](https://github.com/narnaud/git-loom/commit/79e0274b304b580f749cfad09a946762dd689ad4)) by @narnaud
* **gui:** credit Slint in an about of the window ([6997d54](https://github.com/narnaud/git-loom/commit/6997d54ab4010230f2a865b569426dbd08f4a73d)) by @narnaud
* **gui:** drag pieces onto each other to fold, move or commit them ([b282d9f](https://github.com/narnaud/git-loom/commit/b282d9ff22bef8e8046b0ef2e295ec171c9316d0)) by @narnaud
* **gui:** draw buttons, boxes and fields of the window's own ([516f959](https://github.com/narnaud/git-loom/commit/516f959ce7332ddd4594b3869ad68567a1b124a4)) by @narnaud
* **gui:** draw the window in neutral ink ([8b497d0](https://github.com/narnaud/git-loom/commit/8b497d051ff96ed74909d3afbe6bbfc6baa3698e)) by @narnaud
* **gui:** fold or move the selection where a click says ([714baff](https://github.com/narnaud/git-loom/commit/714baffb0640521bc8fde3d7b102edb8b43520cf)) by @narnaud
* **gui:** fold the hunks picked where a click says ([5f71d9f](https://github.com/narnaud/git-loom/commit/5f71d9fa3a627788a09328ea5d2510a743bfb618)) by @narnaud
* **gui:** give a card to the subject of its commit ([0193a11](https://github.com/narnaud/git-loom/commit/0193a118ba39c03863c96490d005bd8fc36aad80)) by @narnaud
* **gui:** head a commit's diff with who made it and why ([33bfeb2](https://github.com/narnaud/git-loom/commit/33bfeb27fe61b8f86311893a91c82252f985c3be)) by @narnaud
* **gui:** keep the header of a file over its lines as they scroll ([40705b2](https://github.com/narnaud/git-loom/commit/40705b252739cfe3e5e11e7daaf8c22d830b560f)) by @narnaud
* **gui:** lay the window out in Slint, sized by the system font ([37223e8](https://github.com/narnaud/git-loom/commit/37223e8a9b5aa7618577f867597e88dee8245dd0)) by @narnaud
* **gui:** list the local changes in a pane left of the board ([e316559](https://github.com/narnaud/git-loom/commit/e3165597329db00139cb128d4f696edb3bb844c7)) by @narnaud
* **gui:** make and merge a branch from a row of the trunk ([3434a61](https://github.com/narnaud/git-loom/commit/3434a612dcbebcc13bed0c66c50eb85aea973efa)) by @narnaud
* **gui:** make the bar the window's title bar ([13abb3c](https://github.com/narnaud/git-loom/commit/13abb3cd23f3b201d3c651fae5ad29f17b179bb6)) by @narnaud
* **gui:** mark what changed in a line edited in place ([a4c6b30](https://github.com/narnaud/git-loom/commit/a4c6b303e1abc8805a27b0fa9c9ec0f3268b6d2b)) by @narnaud
* **gui:** name a file before its folder, with the lines it changes ([6f6e20e](https://github.com/narnaud/git-loom/commit/6f6e20e5a53295c7d7f481c0e57f8fb94e2e4da3)) by @narnaud
* **gui:** open a commit onto its files, close a branch onto its name ([b68602e](https://github.com/narnaud/git-loom/commit/b68602e2b891ae7326ee83a92e55d42e33f780db)) by @narnaud
* **gui:** open the menu of the selection from the inspector ([0d410e5](https://github.com/narnaud/git-loom/commit/0d410e57f4cda985cbe7f4776352e4b2ba768e79)) by @narnaud
* **gui:** pick hunks in the viewer of the inspector ([e38ae2e](https://github.com/narnaud/git-loom/commit/e38ae2eca7871598beec69dbb250483468153df4)) by @narnaud
* **gui:** read a diff into files, hunks and numbered lines ([aa6e1d7](https://github.com/narnaud/git-loom/commit/aa6e1d7a7093b5e03026a81d1cb948287b878417)) by @narnaud
* **gui:** read the repository again once it changed ([bc2f328](https://github.com/narnaud/git-loom/commit/bc2f32805d2ed1f636de7800f9cfee54fefb6d77)) by @narnaud
* **gui:** read the trace and the help over the window ([fe83a36](https://github.com/narnaud/git-loom/commit/fe83a369ba43ab3632aa6330b5e0cc33e56ea1fa)) by @narnaud
* **gui:** render the window with Skia by default ([604b90b](https://github.com/narnaud/git-loom/commit/604b90b7d2feb17cb13916589b2cb0029d4ec6cb)) by @narnaud
* **gui:** resolve a paused operation in the window ([1e38a26](https://github.com/narnaud/git-loom/commit/1e38a26c7c97553007a11621f5d665cf7734b2a1)) by @narnaud
* **gui:** run commands from a context menu and the inspector ([d036ea0](https://github.com/narnaud/git-loom/commit/d036ea01bfc69b5ea9e4db3247429634e2bfa12b)) by @narnaud
* **gui:** say on a tag how many commits are left to push ([230167f](https://github.com/narnaud/git-loom/commit/230167fc829e6a1170af58137fcd38e1046b70dd)) by @narnaud
* **gui:** say what happened to a file with one icon ([7092c06](https://github.com/narnaud/git-loom/commit/7092c06c57dbc346740a3cb71e76c6b9dea3aedb)) by @narnaud
* **gui:** select what is on the board ([a4f4536](https://github.com/narnaud/git-loom/commit/a4f45361b2b8f75dde4e647157f902a3e834202d)) by @narnaud
* **gui:** set names and headings in semibold ([34144a2](https://github.com/narnaud/git-loom/commit/34144a2dc3cd64540645b75b26fa029c36407007)) by @narnaud
* **gui:** show the board, the integration branch drawn top down ([e0c279f](https://github.com/narnaud/git-loom/commit/e0c279f48c2ab5f2b67eab40f4a6422352a2b347)) by @narnaud
* **gui:** show the diff of the selection in an inspector ([6cf6059](https://github.com/narnaud/git-loom/commit/6cf6059b5e84e92ed148f1c118c36231b7cb7844)) by @narnaud
* **gui:** split a commit at the hunks picked in a picker of its own ([583ddfc](https://github.com/narnaud/git-loom/commit/583ddfc34c25f12c0f91a1ebb9fc5965a383ed6c)) by @narnaud
* **gui:** start the window with `git loom gui` ([3347ca2](https://github.com/narnaud/git-loom/commit/3347ca2c1d2345bc3f8d5f34e82697f8c9f22bb5)) by @narnaud
* **gui:** stop the board's divider where its frames are widest ([42747a2](https://github.com/narnaud/git-loom/commit/42747a2a1b71fcd77b086c8716e8d5050a5b3856)) by @narnaud
* **gui:** update from a button in the middle of the bar ([1ef13e8](https://github.com/narnaud/git-loom/commit/1ef13e8c6eec5d8aeab3b40ae87e11c9cad86e82)) by @narnaud
* **session:** share auto-reload, the working tree watched too ([74b82b0](https://github.com/narnaud/git-loom/commit/74b82b0919de5ba31f467fc1d10c3116acf8b60a)) by @narnaud
* **tui:** keep auto-reload always on ([196dba8](https://github.com/narnaud/git-loom/commit/196dba8d97a2bd174f3d4b218c32329283cb329c)) by @narnaud
* **tui:** mark diff lines clipped at the right edge ([2baf7c9](https://github.com/narnaud/git-loom/commit/2baf7c93738b66ce11cb071dd6177c058d948a35)) by @jangmarker
* **tui:** mark text hidden to the left of the diff ([5ed1843](https://github.com/narnaud/git-loom/commit/5ed18430c60a50effcba0e11326ea59ca9346546)) by @jangmarker
* **tui:** scroll the diff pane sideways ([c459748](https://github.com/narnaud/git-loom/commit/c459748ef4c5dbb1014f72f9e485d9fb2209f239)) by @jangmarker
* **tui:** show and hide the diff pane ([5256c24](https://github.com/narnaud/git-loom/commit/5256c24a8640efabbd9b394b07d7d7223e636f0f)) by @jangmarker


### Bug Fixes 🐞

* **session:** list a pause's files in loom status's order ([5b1c20f](https://github.com/narnaud/git-loom/commit/5b1c20f8dda98c65280dabd7a5b00e383006e8b5)) by @narnaud
* **session:** pass a working file to a command by its path ([8119e1a](https://github.com/narnaud/git-loom/commit/8119e1aefe19f82a6095ef9cc420fdd2b44ad356)) by @narnaud
* **session:** refuse to drop the local changes when there are none ([32bf90e](https://github.com/narnaud/git-loom/commit/32bf90ec4935ba9a3e420ddec70da0b91316e625)) by @narnaud
* **session:** say how to pick hunks again in the front-end's words ([67710d5](https://github.com/narnaud/git-loom/commit/67710d56b48a9267f8fe8fe3f06500d36a049a95)) by @narnaud
* **session:** stage a paused file only while its pause is the one paused ([6a86ab9](https://github.com/narnaud/git-loom/commit/6a86ab95422174b49be4cab6462225ca08a3ae2c)) by @narnaud
* **staging:** stamp a binary entry's index entry too ([25f31d6](https://github.com/narnaud/git-loom/commit/25f31d63a2d694ac3d840869099d5661e5c3b21c)) by @narnaud
* **status:** list the local changes in the order loom status prints them ([e9734fe](https://github.com/narnaud/git-loom/commit/e9734fe44bfc292f9812a47bb7bddbfbc4ab3e8c)) by @narnaud


### Performance Improvements ⚡

* **gui:** read the hunks of the picker once, as it opens ([d462bcd](https://github.com/narnaud/git-loom/commit/d462bcd17cb15ed94cb917ee8fdf465a11c4cd42)) by @narnaud
* **staging:** read each side of a pick with one diff, not two per file ([d6b32a8](https://github.com/narnaud/git-loom/commit/d6b32a8cdf03ca704fb8811078e16f194a613312)) by @narnaud
* **tui:** compute no diff while the diff pane is hidden ([b3d5520](https://github.com/narnaud/git-loom/commit/b3d5520c4bcb62ab0b6efcebd15c337cec1e8d12)) by @narnaud


### Documentation

* **demo:** record the GUI video from a tape played on the window ([f739656](https://github.com/narnaud/git-loom/commit/f739656795e8b05eeb962e0c5ee204bd9f7e0a8f)) by @narnaud


### Changes

* build the weave from the commit graph, not a working-tree scan ([f67f6c0](https://github.com/narnaud/git-loom/commit/f67f6c096f5ccf6c48c54c9fc9fc604d5391654c)) by @narnaud
* move `loom continue`/`abort` out of `core::transaction` ([a43a2b5](https://github.com/narnaud/git-loom/commit/a43a2b5012caba00c6584d6fb1110559664dea55)) by @narnaud
* **session:** let an action carry the message typed for it ([42704c3](https://github.com/narnaud/git-loom/commit/42704c395622a28c0eb9357ec02c1a5b23361a2b)) by @narnaud
* **session:** name a command's arguments by the tree's short IDs in one place ([abb9624](https://github.com/narnaud/git-loom/commit/abb962421ad33e627da32caca8579b0bf6164bb7)) by @narnaud
* **session:** open a session in one place ([82b85ca](https://github.com/narnaud/git-loom/commit/82b85ca5a15b0696158d4a09a357a7c9890479c4)) by @narnaud
* share resumable completion and context parsing ([72d086a](https://github.com/narnaud/git-loom/commit/72d086af1701ce20faca596a2358d792e3359a4f)) by @narnaud


### Tests

* **session:** wait out what FSEvents tells of the setup ([58bafd4](https://github.com/narnaud/git-loom/commit/58bafd4dc09a30d9df87f1ef11c4061482246943)) by @narnaud


### Other

* **deps:** bump clap from 4.6.7 to 4.6.9 ([d62ec86](https://github.com/narnaud/git-loom/commit/d62ec862a1675936d56fe1625562be7fddb46354)) by @dependabot[bot]

## [1.2.0](https://github.com/narnaud/git-loom/compare/v1.1.0...v1.2.0) (2026-11-22)


### Features ✨

* **tui:** turn auto-reload on by default ([673f567](https://github.com/narnaud/git-loom/commit/673f567ac440cd0b4c233794ee7717b1410967cf)) by @narnaud


### Bug Fixes 🐞

* **session:** draw the move of a root commit without a cycle ([ceeaf9f](https://github.com/narnaud/git-loom/commit/ceeaf9ff7a08361549ffda65e34d06e5c4b2671c)) by @narnaud
* **session:** file an action's last lines before summing it up ([f1e7cfd](https://github.com/narnaud/git-loom/commit/f1e7cfd8744f6a94e839ba51343b2bc0f97d0f2b)) by @narnaud
* **session:** never start an action in place of the one running ([5f797fb](https://github.com/narnaud/git-loom/commit/5f797fbc5d22290efa4109a219e3c5471dd36422)) by @narnaud
* **session:** refuse a fold of no rows instead of panicking ([08ee8d3](https://github.com/narnaud/git-loom/commit/08ee8d378ce61b838b460fddc7d3a995f9419887)) by @narnaud
* **session:** refuse a split pick that keeps no hunk for the first commit ([bf0c32b](https://github.com/narnaud/git-loom/commit/bf0c32be182dad42539a894785cebc7d4c4e7095)) by @narnaud
* **session:** refuse an absorb of an empty selection or an unnamed file ([80abb95](https://github.com/narnaud/git-loom/commit/80abb9555743724cccfdabe49f679cf9d0e478d8)) by @narnaud
* **session:** tell a paused operation from one restarted on its commit ([6385a7d](https://github.com/narnaud/git-loom/commit/6385a7dde205c937f5f1464850f91892e626ae15)) by @narnaud


### Changes

* build git-loom as a library with a thin executable ([ed7016a](https://github.com/narnaud/git-loom/commit/ed7016aa04c84b864fe9f2ab04484e0bbca317eb)) by @narnaud
* **session:** keep to their module what only it uses ([0ff0d1f](https://github.com/narnaud/git-loom/commit/0ff0d1f73f80d77e3afc12712509aae06079c7fd)) by @narnaud
* **session:** leave the clock of the wait to the front-end ([b535ad2](https://github.com/narnaud/git-loom/commit/b535ad2df4d8164b353dedea2557e234a01c4f61)) by @narnaud
* **session:** list where a new commit can go in session::targets ([7729313](https://github.com/narnaud/git-loom/commit/772931332cba5289630bc6c4ac3f707686697025)) by @narnaud
* **session:** move action dispatch out of tui::app ([64c2620](https://github.com/narnaud/git-loom/commit/64c26203f1c63b5167b3b9501b1cd203dbf836ea)) by @narnaud
* **session:** move the diff text of a row out of tui::app ([e332db7](https://github.com/narnaud/git-loom/commit/e332db70877fcf301994cfe52f6dce00c026be9b)) by @narnaud
* **session:** move the fold, move and split targets out of tui::app ([4c72eeb](https://github.com/narnaud/git-loom/commit/4c72eeb81dc13f9b65f1f7e13db8ef2b7774ef3f)) by @narnaud
* **session:** move the paused operation out of tui::app ([51bfe4d](https://github.com/narnaud/git-loom/commit/51bfe4d835605353724eae183da55f52e38b7d3f)) by @narnaud
* **session:** move the row model and the reload watch out of tui ([f6b081d](https://github.com/narnaud/git-loom/commit/f6b081dbc4339c04042f1a50afc81b1f56b89cc0)) by @narnaud
* **session:** move the snapshot and its previews out of tui::app ([84947af](https://github.com/narnaud/git-loom/commit/84947af1bdafef6ce862565666373b38bb4229d5)) by @narnaud
* **session:** move what a hunk pick is for out of tui::app ([322dcf2](https://github.com/narnaud/git-loom/commit/322dcf288dfdb6025e512c4a2b2c4a55f47f20cb)) by @narnaud
* **session:** name a refusal once, and hand a refused split its log line ([a8f5b7b](https://github.com/narnaud/git-loom/commit/a8f5b7bbf34e226daed27a7368613929dd32f4ae)) by @narnaud
* **session:** run actions and hunk reads on one shared worker ([e5eaf3d](https://github.com/narnaud/git-loom/commit/e5eaf3d305ba5bb4a3944127731eb25aeeb8889c)) by @narnaud
* **session:** say in the session which rows each command takes ([00e88b0](https://github.com/narnaud/git-loom/commit/00e88b0b325decc2a1517ac8f807c23dd885c211)) by @narnaud
* **session:** say what a diff line is apart from how the TUI styles it ([c8f6e97](https://github.com/narnaud/git-loom/commit/c8f6e97cb52f44b0f989d6c3a91a49c9438f67c0)) by @narnaud
* **session:** sum an action's log up in LogEntry ([91a3b61](https://github.com/narnaud/git-loom/commit/91a3b612055472e87aed5f62d0d5cd5d50ac9c70)) by @narnaud
* **ui:** let the front-end word what a command hints at ([9133cb0](https://github.com/narnaud/git-loom/commit/9133cb070b61edf5b6a9206da239774843cb4a65)) by @narnaud


### Tests

* find the binary from cargo's per-unit harness directory ([e78c059](https://github.com/narnaud/git-loom/commit/e78c059abe72d24ccc660852a5ae4560db6b2874)) by @narnaud
* **session:** build the rows of the command tests in one place ([7acd51b](https://github.com/narnaud/git-loom/commit/7acd51be702f8f9028874546b280b2317c1cd8bf)) by @narnaud
* **session:** pin the summary of a log and where a commit may move ([3b4df8e](https://github.com/narnaud/git-loom/commit/3b4df8e25eb4c55c544b215c312d254828016e4c)) by @narnaud


### Other

* **deps:** bump inquire from 0.9.4 to 0.9.5 ([7c5540d](https://github.com/narnaud/git-loom/commit/7c5540dacd05bc6fa378a3ff1cc527e96f01d2fa)) by @dependabot[bot]

## [1.1.0](https://github.com/narnaud/git-loom/compare/v1.0.0...v1.1.0) (2026-11-11)


### Features ✨

* **push:** add --draft to open the PR as a draft ([2605207](https://github.com/narnaud/git-loom/commit/2605207d5a4552a63a0dea678dededca734b3211)) by @narnaud
* **status:** show the remote indicator for branches on Gerrit ([2eabeaa](https://github.com/narnaud/git-loom/commit/2eabeaa18bf40421ee57c013ad5e7dc11ac7903e)) by @dfaure-kdab
* **tui:** `A` toggles auto-reload on changes from other terminals ([b20446c](https://github.com/narnaud/git-loom/commit/b20446c8fdb201dc2c2fe990d9dd3e89be13aa58)) by @jangmarker
* **tui:** show tabs in diffs as loom.tuiTabWidth spaces ([2d612af](https://github.com/narnaud/git-loom/commit/2d612aff2920abfb6dc93ace6028593275a1f23d)) by @narnaud


### Documentation

* Add gif video of TUI ([c19c6a1](https://github.com/narnaud/git-loom/commit/c19c6a19387b6550af3161af7aa2abd1214f03d7)) by @narnaud


### Tests

* **agent:** strip the padding BSD wc puts on the line count ([f57974e](https://github.com/narnaud/git-loom/commit/f57974e0e2e0a418b006fff4ecf73e10f53885ea)) by @jangmarker


### Other

* **claude:** share permissions in settings.json, untrack settings.local.json ([11a8f8a](https://github.com/narnaud/git-loom/commit/11a8f8a885051c2cbaf4d426021911919deb7546)) by @jangmarker

## [1.0.0](https://github.com/narnaud/git-loom/compare/v0.29.0...v1.0.0) (2026-11-02)


### Bug Fixes 🐞

* **cli:** show cont, not c and a, in the help for continue and abort ([d5d9c88](https://github.com/narnaud/git-loom/commit/d5d9c88340bc6390cac764a0efd88996d251519e)) by @narnaud


### Documentation

* announce git-loom 1.0 ([e2e07b4](https://github.com/narnaud/git-loom/commit/e2e07b409efe962dba4946c1cec552448c7b18cd)) by @narnaud
* say what 1.0 keeps stable ([8dbaf62](https://github.com/narnaud/git-loom/commit/8dbaf6257c341f76f0f46e90fa180ad832b5a452)) by @narnaud
* Update videos to the latest git-loom ([da85732](https://github.com/narnaud/git-loom/commit/da85732a49bae01d3ee2f57cba83e13e45dd9d30)) by @narnaud


### Other

* release 1.0.0 ([4bd1043](https://github.com/narnaud/git-loom/commit/4bd10437f2f88a670a514d0ba8c633f827db69b1)) by @narnaud

## [0.29.0](https://github.com/narnaud/git-loom/compare/v0.28.0...v0.29.0) (2026-10-25)


### Features ✨

* **commit:** commit again after a hook fixed the files ([d064e13](https://github.com/narnaud/git-loom/commit/d064e1336fff57b338069c5be06085051b8b1c72)) by @dfaure-kdab
* **push:** leave Change-Id trailers out of PR descriptions ([3344a68](https://github.com/narnaud/git-loom/commit/3344a680402fb7398b01f8a9bebfa07c82d94d9f)) by @dfaure-kdab
* **shortid:** spell persistent IDs as alternating consonants and vowels ([113eea8](https://github.com/narnaud/git-loom/commit/113eea8ac9b455277fd70a1dbd1da57c9e904697)) by @narnaud
* **tui:** `u` on a branch offers to take its remote version ([5984408](https://github.com/narnaud/git-loom/commit/598440832bd158cf0c33cf877c0cb39d57a2b5d4)) by @narnaud
* **update:** take a branch's remote version with `loom update <branch>` ([5bfbf84](https://github.com/narnaud/git-loom/commit/5bfbf84bacb7fe759234ab8fa43e4a14a5123841)) by @narnaud


### Bug Fixes 🐞

* check a staged deletion's path on disk byte for byte ([f98b498](https://github.com/narnaud/git-loom/commit/f98b49830704b7e330af0719a4ac1ff486c34baa)) by @narnaud
* **push:** run gh as an account that can push to the head repo ([bc26a09](https://github.com/narnaud/git-loom/commit/bc26a091cdb6a7308e67ff62ebe690320b089281)) by @dfaure-kdab
* refuse a file removed from the index but kept on disk before any reset or autostash ([697eb55](https://github.com/narnaud/git-loom/commit/697eb557bc2352f12d9d63b78de31af77d762250)) by @narnaud
* tell the user to move a kept file out of the repository, not to stash it ([a333feb](https://github.com/narnaud/git-loom/commit/a333febb3aacd3776c2b2ad5ddf5eb078dd709e0)) by @narnaud


### Tests

* **integration:** run the scripts concurrently on a copied fixture ([d449f76](https://github.com/narnaud/git-loom/commit/d449f762a3aabd433e6abfefdda06f6a43ea3887)) by @narnaud
* **show:** skip the pager case where util-linux script is missing ([79d67b7](https://github.com/narnaud/git-loom/commit/79d67b76e0b6a529a4c2de845b995b14a5849c08)) by @narnaud
* skip the non-UTF-8 name test on macOS, whose filesystems refuse such a name ([d90c809](https://github.com/narnaud/git-loom/commit/d90c809078be5806ddf5dd4b9678dec382af9196)) by @narnaud

## [0.28.0](https://github.com/narnaud/git-loom/compare/v0.27.0...v0.28.0) (2026-10-18)


### ⚠ BREAKING CHANGES

* Git 2.40 to 2.42 are refused; loom needs Git 2.43 or later.
* **cli:** `loom branch -t/--target` is now only `--on`, `loom commit --integration` only `-l/--loose`, and `loom agent init` only `loom agent install`.

### Features ✨

* **branch:** rename -t/--target to --on ([350d261](https://github.com/narnaud/git-loom/commit/350d261630e271125b777bf3d522915f64fdae08)) by @narnaud, closes [#371](https://github.com/narnaud/git-loom/issues/371)
* **cli:** drop the pre-1.0 aliases --target, --integration and agent init ([45f8ae9](https://github.com/narnaud/git-loom/commit/45f8ae9291441ebd0907fce12e0e6f0565084631)) by @narnaud
* **config:** spell loom.remoteType and loom.pushRemote in camelCase ([48e3f1c](https://github.com/narnaud/git-loom/commit/48e3f1ce2fb9419d9b37e64cb6bae585fe2a6681)) by @narnaud
* **init:** offer a GitHub fork's parent as upstream ([b4b8a91](https://github.com/narnaud/git-loom/commit/b4b8a914b6d3a6b88919c7736ceebf93f10749ef)) by @narnaud
* **merge:** list remote branches under their own heading in the TUI ([9cc2591](https://github.com/narnaud/git-loom/commit/9cc2591ae97347d74afc65d7338dd99df0294702)) by @narnaud
* **merge:** merge over uncommitted changes ([787acb5](https://github.com/narnaud/git-loom/commit/787acb5191d03a83cd795e6a1ada065fe02d1505)) by @narnaud, closes [#421](https://github.com/narnaud/git-loom/issues/421)
* **push:** detect Gerrit by its SSH port ([39df75e](https://github.com/narnaud/git-loom/commit/39df75ee241fd4ab38096042cbf67828f985a1dd)) by @narnaud
* **tui:** merge and unmerge branches with M and U ([eea7708](https://github.com/narnaud/git-loom/commit/eea770829ec1551416d95269d66c02bce8a185fe)) by @narnaud, closes [#397](https://github.com/narnaud/git-loom/issues/397)
* **tui:** tint the rows a pending fold or commit takes ([736fdfe](https://github.com/narnaud/git-loom/commit/736fdfe596e2ae4255ee4e244d887673e42ab486)) by @narnaud
* **tui:** title whole-file entries `Whole file` in the hunk selector ([96e45d1](https://github.com/narnaud/git-loom/commit/96e45d149b6f86499ebc0a53abf5536ac2450316)) by @narnaud


### Bug Fixes 🐞

* **commit:** create a new -b branch only once the commit exists ([946b707](https://github.com/narnaud/git-loom/commit/946b70710925a2be67c1770bff69ff7a8f5230f7)) by @narnaud, closes [#430](https://github.com/narnaud/git-loom/issues/430)
* **continue:** keep an emptied target, hand back a skipped fixup's change ([e54d781](https://github.com/narnaud/git-loom/commit/e54d7812b6816585d44a33da661684330ebe8cf8)) by @narnaud
* **git:** keep saved patches byte for byte ([df33563](https://github.com/narnaud/git-loom/commit/df33563e97f2ee4f9152b6419c11cdc90bba3a16)) by @narnaud
* **hunks:** keep the \r of CRLF lines ([a725ae7](https://github.com/narnaud/git-loom/commit/a725ae77a299e14886bf05269356269f77cf300d)) by @narnaud
* **merge,unmerge:** refuse what they would get wrong ([f692a4d](https://github.com/narnaud/git-loom/commit/f692a4df06409037527c88a2c3093818e247c913)) by @narnaud
* **push:** show Gerrit's links and set the upstream on a wip/ push ([a4326be](https://github.com/narnaud/git-loom/commit/a4326be7a45a18b76e3c2ac1e71681956a6136ea)) by @narnaud, closes [#443](https://github.com/narnaud/git-loom/issues/443)
* read the upstream's remote and branch from the branch config ([6d957f4](https://github.com/narnaud/git-loom/commit/6d957f47767abe05ef6d99c3b5b9c139ad3b5409)) by @narnaud, closes [#442](https://github.com/narnaud/git-loom/issues/442) [#456](https://github.com/narnaud/git-loom/issues/456)
* **reword:** save the state before the editor opens inside the rebase ([fd7ae4a](https://github.com/narnaud/git-loom/commit/fd7ae4aade586ae64210cabf445e8b5a75308af2)) by @narnaud
* **reword:** take the linear todo only outside an integration branch ([ee39d43](https://github.com/narnaud/git-loom/commit/ee39d43ed2b876227f6fb9a4ae9606cf4a1f5bfc)) by @narnaud, closes [#441](https://github.com/narnaud/git-loom/issues/441)
* **tui:** keep the menu inside a terminal narrower than 20 columns ([2b59ef7](https://github.com/narnaud/git-loom/commit/2b59ef743812d56157dd08427c2d5d992b747e7e)) by @narnaud, closes [#446](https://github.com/narnaud/git-loom/issues/446)
* **tui:** refuse every non-navigation key while placing ([4bb666f](https://github.com/narnaud/git-loom/commit/4bb666f5ff0b9abbee16c2cd5683f68719a628c3)) by @narnaud, closes [#388](https://github.com/narnaud/git-loom/issues/388)
* **update:** keep branches whose upstream a fetch did not prune ([b58e2e6](https://github.com/narnaud/git-loom/commit/b58e2e6f329960f47311e4ced0ad3064190351e9)) by @narnaud, closes [#383](https://github.com/narnaud/git-loom/issues/383)
* **update:** never remove the upstream's local branch as merged ([dd25936](https://github.com/narnaud/git-loom/commit/dd259363d9002f8c26f3b330b2241957ac785f81)) by @narnaud
* **weave:** refuse an octopus merge on the integration line ([c4c22fc](https://github.com/narnaud/git-loom/commit/c4c22fcfce26dcb3f433c503b52e1e81c67c1141)) by @narnaud, closes [#450](https://github.com/narnaud/git-loom/issues/450)


### Documentation

* add demo videos and the scripts that render them ([ee205b5](https://github.com/narnaud/git-loom/commit/ee205b5aac43bf61b5d77be8714be767354141b3)) by @narnaud
* **continue:** a resolution that empties a commit drops it ([b094b4a](https://github.com/narnaud/git-loom/commit/b094b4a5d5aa2c30a6ee6f975607aca1e579bb85)) by @narnaud
* **continue:** say what every command reports after an emptied resolution ([a540123](https://github.com/narnaud/git-loom/commit/a5401234905600bdae51b36c69a507e547ca5b24)) by @narnaud
* **demo:** open the CLI video on init, pin status on the left ([6d6f96c](https://github.com/narnaud/git-loom/commit/6d6f96cbb04947cc3860581d6d4071522492f195)) by @narnaud
* **demo:** show the TUI's main actions at a faster pace ([b650ed2](https://github.com/narnaud/git-loom/commit/b650ed2b9312680dd2d95b1d806fe00ada221fc0)) by @narnaud
* **readme:** drop the early-development note ([9e16b1b](https://github.com/narnaud/git-loom/commit/9e16b1ba714bb9b8d76e2ac879c21e44734be206)) by @narnaud
* show the demo videos in the introduction, link them from the README ([ff48003](https://github.com/narnaud/git-loom/commit/ff48003a60c4e515f11bd9fc29231c695ee23b70)) by @narnaud
* **skill:** tell agents that raw git does not take short IDs ([c153e51](https://github.com/narnaud/git-loom/commit/c153e51f508983577bfc89ab2eb78e0af574f795)) by @dfaure-kdab
* **skill:** warn that a directory path takes its untracked files ([d8554a0](https://github.com/narnaud/git-loom/commit/d8554a03460b6f7ed0ab64921e3ae4b0f1b628c7)) by @dfaure-kdab
* **spec:** drop a cancelled pick's hunk read unread ([e9a758c](https://github.com/narnaud/git-loom/commit/e9a758c6fddefced653a17748a1d079a300353f6)) by @narnaud
* **spec:** show swap's real success message ([ee4f88d](https://github.com/narnaud/git-loom/commit/ee4f88de58a84292c178eafdc7b79b7841a584f1)) by @narnaud, closes [#444](https://github.com/narnaud/git-loom/issues/444)
* stop promising the rename status R ([4061369](https://github.com/narnaud/git-loom/commit/406136985d4dbf46de7edcb41f795ddd3d843072)) by @narnaud, closes [#448](https://github.com/narnaud/git-loom/issues/448)
* trim the docs to user-facing behavior, add an AI agent tutorial ([0603dca](https://github.com/narnaud/git-loom/commit/0603dca598953215d63d45460936f43c9cc75704)) by @narnaud


### Changes

* **agent:** store the status and push payloads as raw JSON ([ef4fec8](https://github.com/narnaud/git-loom/commit/ef4fec8bf9d27ef0e48d368c15a4429307a946ae)) by @narnaud, closes [#453](https://github.com/narnaud/git-loom/issues/453)
* **core:** move hidden-branch policy out of the status command ([bd5e9ef](https://github.com/narnaud/git-loom/commit/bd5e9ef1816987a3091637b2f7fbd016a7ffd878)) by @narnaud, closes [#387](https://github.com/narnaud/git-loom/issues/387)
* **git-args:** stop checking what forwarded arguments make git do ([5858b1d](https://github.com/narnaud/git-loom/commit/5858b1dcc29ba0083dfea732d2c19f24c483e293)) by @narnaud
* move library code that commands borrowed from each other into core ([3f455d0](https://github.com/narnaud/git-loom/commit/3f455d0a624e6648d23d4920be0c102171adac82)) by @narnaud
* **staging:** take the hunk selector as a parameter ([e411132](https://github.com/narnaud/git-loom/commit/e41113250f4a1113b1c160823390d0d451ceed57)) by @narnaud, closes [#455](https://github.com/narnaud/git-loom/issues/455)
* **trace:** move the logger out of the trace command module ([c960d91](https://github.com/narnaud/git-loom/commit/c960d912a8c89c0e9382d4e58b16bfecf48e088c)) by @narnaud, closes [#394](https://github.com/narnaud/git-loom/issues/394)
* **tui:** move centered and highlight_backticks to widgets::common ([096584d](https://github.com/narnaud/git-loom/commit/096584d1716c8485f1eb6f194151d7c766b697ae)) by @narnaud, closes [#454](https://github.com/narnaud/git-loom/issues/454)


### Tests

* **commit:** drain stdin in the fake gpg so signing never races git ([1e3bf9d](https://github.com/narnaud/git-loom/commit/1e3bf9de9564bb069abc9f60793768593ca89710)) by @narnaud
* **tui:** keep the fixture's diff out of the process cwd ([5901cbd](https://github.com/narnaud/git-loom/commit/5901cbdc04930b471eb55b8b415237d8b864e699)) by @narnaud, closes [#447](https://github.com/narnaud/git-loom/issues/447)


### Other

* **deps:** bump serde_json from 1.0.151 to 1.0.154 ([cd2e75d](https://github.com/narnaud/git-loom/commit/cd2e75df6866b96a6eee2dc2f649976c6aa57fa7)) by @dependabot[bot]
* lower rust-version to 1.88 and check it in CI ([e738f60](https://github.com/narnaud/git-loom/commit/e738f608da9c19d0a5b3f89f83aa2360335eff47)) by @narnaud
* require Git 2.43 and test it in CI ([eb9a121](https://github.com/narnaud/git-loom/commit/eb9a1219cdb84bdc9c08d604aa39426ca4341f82)) by @narnaud

## [0.27.0](https://github.com/narnaud/git-loom/compare/v0.26.0...v0.27.0) (2026-10-11)


### ⚠ BREAKING CHANGES

* **cli:** drop the c/a aliases of continue/abort
* **status:** `loom status <N>` and `loom <N>` are now `loom status -n <N>` and `loom -n <N>` (long form `--context`).
* **branch:** `loom branch new|create <name>` is now `loom branch <name>`, `loom branch merge` is `loom merge`, and `loom branch unmerge` is `loom unmerge`. No alias keeps the old spellings, since it would reserve those names again.
* **fold:** `am` is no longer an alias of `fold`; use `amend`.
* **agent:** `loom agent init` is now `loom agent install`; the old spelling still works as a hidden alias.

### Features ✨

* **absorb:** forward `git commit` options after `--` ([33bc64c](https://github.com/narnaud/git-loom/commit/33bc64c0fb4e389eb52c51ce20bd8c5d63d69c86)), closes [#291](https://github.com/narnaud/git-loom/issues/291)
* **agent:** rename `agent init` to `agent install` ([c2bb6af](https://github.com/narnaud/git-loom/commit/c2bb6afc21e474a0b4dc450583da64584d7040dd)), closes [#377](https://github.com/narnaud/git-loom/issues/377)
* **branch:** flatten `branch`, make `merge` and `unmerge` top-level ([1623e9f](https://github.com/narnaud/git-loom/commit/1623e9f27fa5e939fd93096bf7d8875e2f7db40e)), closes [#370](https://github.com/narnaud/git-loom/issues/370)
* **cli:** drop the c/a aliases of continue/abort ([eab69d7](https://github.com/narnaud/git-loom/commit/eab69d7facd90c1565608c397ca3f2731c4fb86c)), closes [#380](https://github.com/narnaud/git-loom/issues/380)
* **commit:** rename -i/--integration to -l/--loose ([15e9a4f](https://github.com/narnaud/git-loom/commit/15e9a4fbf3c8838d5c89a14f1a0db097273ad885)), closes [#373](https://github.com/narnaud/git-loom/issues/373)
* **fold:** drop the alias `am` ([2871bf0](https://github.com/narnaud/git-loom/commit/2871bf0c3481a20ef77c8aa4c9a53501e88f7c0f)), closes [#379](https://github.com/narnaud/git-loom/issues/379)
* **push:** create a lone GitHub PR directly, then open it ([b04ea26](https://github.com/narnaud/git-loom/commit/b04ea2650937c5ce8ec92dd0ce13026ca327e783)) by @narnaud
* **push:** create PRs in agent mode, report them as JSON, add --title ([814ece3](https://github.com/narnaud/git-loom/commit/814ece3d7596a5decb04838adfe80d00eb60de99)) by @narnaud
* **push:** print the PR URL instead of opening a browser ([b227fbd](https://github.com/narnaud/git-loom/commit/b227fbd4700e7448531465a12c29a689e084df23)) by @narnaud
* **push:** report every forge's push the same way ([ac222fe](https://github.com/narnaud/git-loom/commit/ac222fe55f5eb948458e21ce4ada1b160a860865)) by @narnaud
* **push:** settle the remote type once, asking when it is not detected ([34d2e71](https://github.com/narnaud/git-loom/commit/34d2e71278bb4164e9ce12b187030ac2633cde00)) by @narnaud
* **reword:** forward `git commit` options after `--` ([307d32e](https://github.com/narnaud/git-loom/commit/307d32e4f9183a9970e2138ac5f084611e650471)), closes [#291](https://github.com/narnaud/git-loom/issues/291)
* **split:** forward `git commit` options after `--` ([655fbbe](https://github.com/narnaud/git-loom/commit/655fbbecd079ea052d9fbdc05ab79463b11190de)), closes [#291](https://github.com/narnaud/git-loom/issues/291)
* **status:** take the context depth as -n/--context ([a22b212](https://github.com/narnaud/git-loom/commit/a22b21227dc5417ddaeaf3c1af75aa022f0e050c)), closes [#378](https://github.com/narnaud/git-loom/issues/378)
* **tui:** continue or abort a paused operation without leaving ([a09ecb3](https://github.com/narnaud/git-loom/commit/a09ecb3693d93396c843579379978fcda6a79cdc)) by @narnaud
* **tui:** open the trace with T, like the log's L ([bc21a7c](https://github.com/narnaud/git-loom/commit/bc21a7cb1be14d9533ddd1d1c5a92b0478de3eb5)) by @narnaud
* **tui:** push a branch with p, force-push it with P ([4e3aed8](https://github.com/narnaud/git-loom/commit/4e3aed84a0ad0d909f13509943f0024efe18472a)) by @narnaud
* **tui:** show the latest trace with t ([b42eede](https://github.com/narnaud/git-loom/commit/b42eede684527c96ca5b16e99ce0d459eb5fb6f7)) by @narnaud
* **tui:** size the help popup to its content ([229a3de](https://github.com/narnaud/git-loom/commit/229a3de2ea3d98d913af6c87c9896fc552face75)) by @narnaud
* **weave:** keep mtimes of unchanged files across a rebase ([7ffe9a3](https://github.com/narnaud/git-loom/commit/7ffe9a35a4c989a85b6c3ba8b3de9bc89b2d013a)) by @narnaud


### Bug Fixes 🐞

* **branch:** report a paused merge as `loom branch merge` ([9ffc5be](https://github.com/narnaud/git-loom/commit/9ffc5be0312812b7ecbf7e82cb77d6af55b72b09)), closes [#396](https://github.com/narnaud/git-loom/issues/396)
* **changeid:** read trailers past a `---` line in the message ([7037004](https://github.com/narnaud/git-loom/commit/70370043633f1f90986809cbb49f5f9a70296453)) by @narnaud
* **cli:** accept --no-color and --theme after the subcommand ([053943c](https://github.com/narnaud/git-loom/commit/053943c420827f4835cdf02f7727bedb174bcec2)), closes [#375](https://github.com/narnaud/git-loom/issues/375)
* **cli:** reject the status shortcuts before another command ([51e87b2](https://github.com/narnaud/git-loom/commit/51e87b25775bf6441487109b27aca03a19582a32)) by @narnaud
* **diff:** treat ../path as a file, not a commit range ([c9efda5](https://github.com/narnaud/git-loom/commit/c9efda52ee14cddc5eeaa74c7e7d8343de38bbdc)), closes [#361](https://github.com/narnaud/git-loom/issues/361)
* **git:** pass loom's own paths to git as literal pathspecs ([4250142](https://github.com/narnaud/git-loom/commit/42501427c1f652e54ac8da1a21e3a2515b6caa3a)) by @narnaud
* name rewritten commits by their persistent ID in success messages ([1b54f6b](https://github.com/narnaud/git-loom/commit/1b54f6b2208df7b2cd3926443ce32fd30c205fa7)) by @dfaure-kdab
* **push:** run gh as the fork owner's account ([903274a](https://github.com/narnaud/git-loom/commit/903274ab8472edfc0beff46fc9db26256b4e277f)) by @dfaure-kdab
* **show,diff:** don't report a failure when the pager quits early ([01fce17](https://github.com/narnaud/git-loom/commit/01fce178dc9782e4b49cb523bb5c5e6cf58bae62)) by @dfaure-kdab
* **transaction:** block commands on a corrupt state file ([1a4cf80](https://github.com/narnaud/git-loom/commit/1a4cf80e3f6ecdeafa9457c9f107d43ae1fa8189)), closes [#382](https://github.com/narnaud/git-loom/issues/382)
* **weave:** name commits in full in the rebase todo ([cee760b](https://github.com/narnaud/git-loom/commit/cee760b19de85bd8d8c9b1dcd9efabe5da67bbd5)), closes [#359](https://github.com/narnaud/git-loom/issues/359)


### Performance Improvements ⚡

* **graph:** build one stack index per upstack traversal ([9179399](https://github.com/narnaud/git-loom/commit/9179399745f679c8b7aab9f515971ba796be6e0a)), closes [#385](https://github.com/narnaud/git-loom/issues/385)


### Documentation

* **comments:** drop two comments naming code that does not exist ([e89bad3](https://github.com/narnaud/git-loom/commit/e89bad334bd83410345a406bcab098372eb75018)), closes [#389](https://github.com/narnaud/git-loom/issues/389)
* **skill:** warn about hidden branches and what dropping a branch deletes ([bd009d4](https://github.com/narnaud/git-loom/commit/bd009d455546bee51827feec4b3dc9c11f44ab09)) by @dfaure-kdab
* Update screenshots ([ede37e9](https://github.com/narnaud/git-loom/commit/ede37e9a727966c915ceb2b84b6878c078798bba)) by @narnaud
* **update:** describe -y as skipping the confirmation prompt ([3ef8c2a](https://github.com/narnaud/git-loom/commit/3ef8c2ab5f080145fbccf6a2e7c6b9befa898701)), closes [#376](https://github.com/narnaud/git-loom/issues/376)


### Changes

* **core:** move the picker model out of tui ([078438d](https://github.com/narnaud/git-loom/commit/078438de5e5f48714392e5863fce95f0010d5005)), closes [#386](https://github.com/narnaud/git-loom/issues/386)
* **git:** move the shell-quoting helper out of hunk_select ([d00dc8f](https://github.com/narnaud/git-loom/commit/d00dc8f76b1b2a0924b13492c2f8b52f35e8b59f)), closes [#395](https://github.com/narnaud/git-loom/issues/395)
* move branch, merge and unmerge to top-level modules ([47f4a30](https://github.com/narnaud/git-loom/commit/47f4a300e653824c00f91b2cf484e4ac411cf977)) by @narnaud
* **push:** drop legacy visualstudio.com Azure remotes ([e9611e2](https://github.com/narnaud/git-loom/commit/e9611e239eb32239237b85afc624bfd9c8b1e2fa)) by @narnaud


### Tests

* **ci:** make the hostile gitconfig reach libgit2 too ([93d69f4](https://github.com/narnaud/git-loom/commit/93d69f470a44820776f8cdeccfb02f759aa96134)) by @dfaure-kdab
* **repo:** read the twin's hash ID from the allocator ([8b51c73](https://github.com/narnaud/git-loom/commit/8b51c73c96fb2a43a02be97b200dde8aafdfeead)) by @narnaud
* retry writes Windows refuses on a mapped file ([ec337bd](https://github.com/narnaud/git-loom/commit/ec337bd0508ae3cbe26117d8dc9ee133f6d06afb)) by @narnaud


### Other

* **claude:** add a refactorer agent and make code-reviewer git-loom specific ([7f4ef4e](https://github.com/narnaud/git-loom/commit/7f4ef4ee12fc2073514b11e6dcac73a95a392027)) by @narnaud

## [0.26.0](https://github.com/narnaud/git-loom/compare/v0.25.0...v0.26.0) (2026-10-04)


### Features ✨

* **branch:** refuse to merge a branch woven into another worktree's integration branch ([4ed9997](https://github.com/narnaud/git-loom/commit/4ed9997566ea06c53965ac137ba89a70dc2ec70b)) by @narnaud
* **completions:** add bash, zsh and fish completion scripts ([5a829d8](https://github.com/narnaud/git-loom/commit/5a829d8bfc88759301faf76117f795f90c22a98e)) by @narnaud
* **completions:** let Clink users name their own loom macros ([395304d](https://github.com/narnaud/git-loom/commit/395304d82703f5f7adb4e4fce8bdf3b53b3c0aef)) by @narnaud
* **init:** name a linked worktree's integration branch after its directory ([9e4a137](https://github.com/narnaud/git-loom/commit/9e4a137dac04e495a461df29ce5c1c4cfc0f7e7a)) by @narnaud
* **tui:** run loom update with u ([e53929e](https://github.com/narnaud/git-loom/commit/e53929ee3143436c38ef2c46c30f838d43cbe1a7)) by @narnaud
* **worktree:** add worktree new, list and drop ([b92eda9](https://github.com/narnaud/git-loom/commit/b92eda92064536a32c27855a05ef23672068de7a)) by @narnaud
* **worktree:** add wt cd and the loom shell function that changes into a worktree ([547c4ba](https://github.com/narnaud/git-loom/commit/547c4bae026516214e7dcef08fe7253b8504a879)) by @narnaud
* **worktree:** list worktrees when wt is run without a subcommand ([13efe25](https://github.com/narnaud/git-loom/commit/13efe25b10366d0581b9f7157f77ca2ab3aa685e)) by @narnaud
* **worktree:** mark the main and linked worktrees with icons in wt list ([9a795fd](https://github.com/narnaud/git-loom/commit/9a795fd060c8e09650c1988a3ccf7e155caa062a)) by @narnaud
* **worktree:** replace wt cd with wt path and drop the loom shell function ([b880453](https://github.com/narnaud/git-loom/commit/b8804539c8acf07e0d1f430bbe34fe2936cd1b50)) by @narnaud


### Bug Fixes 🐞

* **completions:** bring pwsh and clink flags back in line with the CLI ([d8a2423](https://github.com/narnaud/git-loom/commit/d8a24235453354704adaee140a386ab977ceb7a5)) by @narnaud
* **fold:** keep staged work out of an uncommit from HEAD ([269f97e](https://github.com/narnaud/git-loom/commit/269f97e04ccd715faac6220ff62628e2ed740843)) by @dfaure-kdab
* **split,fold:** keep a rename's deletion in the -p commit hunk picker ([5af3252](https://github.com/narnaud/git-loom/commit/5af3252ac7514fa919761eac9d7dc2a5c89fd3ca)) by @dfaure-kdab
* **split,fold:** keep non-ASCII paths in the commit hunk picker ([6807bb2](https://github.com/narnaud/git-loom/commit/6807bb23c9e0ec51ae96ea5987e335d7c9a18583)) by @dfaure-kdab


### Changes

* **worktree:** allocate worktree short IDs among worktrees only ([1976980](https://github.com/narnaud/git-loom/commit/197698064c511736de65e70fd0f8353f000cb7d3)) by @narnaud


### Tests

* **update:** pin loom.pruneGoneBranches in the TUI update test ([02bce60](https://github.com/narnaud/git-loom/commit/02bce60d3ae33529e95c68ed72fd424e3df2edef)) by @narnaud

## [0.25.0](https://github.com/narnaud/git-loom/compare/v0.24.0...v0.25.0) (2026-09-27)


### Features ✨

* **agent:** answer the -p hunk picker with data ([100b5b1](https://github.com/narnaud/git-loom/commit/100b5b177357e32277042c71936834f3fedd4189)) by @dfaure-kdab
* **agent:** emit the status graph as JSON on stdout ([24782cf](https://github.com/narnaud/git-loom/commit/24782cf18d9e6ec0759634381e20be5496e518ec)) by @narnaud
* **agent:** list an untracked file by size, not by content ([47910fa](https://github.com/narnaud/git-loom/commit/47910fad0e23314118497cf4c02f8944c15e5979)) by @dfaure-kdab
* **agent:** list working-tree hunks too, so -p is never refused ([9d8c3b9](https://github.com/narnaud/git-loom/commit/9d8c3b913fa7be032c75914dadd2dc5f04440a95)) by @dfaure-kdab
* **branch:** weave a new branch above the last merge ([05e55ca](https://github.com/narnaud/git-loom/commit/05e55cacd63ebb5397a5b99eb6e7f58686b7df57)) by @narnaud
* **fold:** forward `git commit` options after `--` ([f940369](https://github.com/narnaud/git-loom/commit/f94036970f0daba89db86e1e61e087242fd33407)) by @dfaure-kdab
* **fold:** move a picked binary file whole with -p ([4b3c161](https://github.com/narnaud/git-loom/commit/4b3c1614752bba447ea7b690cedd62a1d7dc3e78)), closes [#272](https://github.com/narnaud/git-loom/issues/272)
* **rebase:** carry a rebase past a conflict `rerere` already resolved ([78f61fc](https://github.com/narnaud/git-loom/commit/78f61fcf9bbda903c39d0293598d8010496899b0)) by @narnaud
* **status:** put the abbreviated hash next to the short ID ([9c08ec8](https://github.com/narnaud/git-loom/commit/9c08ec8a4ee9dda9b5b50f474e882e52997cb70f)) by @narnaud
* **tui:** absorb local changes with a ([d7f5b81](https://github.com/narnaud/git-loom/commit/d7f5b81d76ee581055825840a5cfc0dd44f0fac1)) by @narnaud
* **tui:** keep every branch in place while placing or moving a commit ([31ddbe8](https://github.com/narnaud/git-loom/commit/31ddbe8c0c73f1d9419bcd2dd7208ecf30a78978)) by @narnaud
* **tui:** mark the source rows of a pending commit or fold ([6a95666](https://github.com/narnaud/git-loom/commit/6a95666a27d315399919df673a482d20fbd3f9b8)) by @narnaud
* **tui:** move a commit with m, previewed where it lands ([3d59a76](https://github.com/narnaud/git-loom/commit/3d59a76dbf19c9261ee5da30a1ebb6cc0875eabe)) by @narnaud
* **tui:** pick hunks with C before placing the commit ([8f1a63c](https://github.com/narnaud/git-loom/commit/8f1a63cd127d9cb51ed607956bb510efa739f3c9)) by @narnaud
* **tui:** split a commit with s/S ([bc9b75b](https://github.com/narnaud/git-loom/commit/bc9b75bfb3180cc9b47d95b9de65d5efe23fadff)) by @narnaud
* **tui:** title the hunk picker with the action it is for ([4274f75](https://github.com/narnaud/git-loom/commit/4274f7560174696dd84b3b0f45b9d917c1b4a8ae)) by @narnaud
* **tui:** trim the status bar and add a ? help popup ([7464dca](https://github.com/narnaud/git-loom/commit/7464dca27802b8a955a1196a19b093bc18f246c5)) by @narnaud
* **tui:** walk the fold targets, tagged with what the fold does ([c668ad9](https://github.com/narnaud/git-loom/commit/c668ad994ba45f2678ee07fcec153ead83a891ce)) by @narnaud


### Bug Fixes 🐞

* **absorb:** park the snapshot instead of dropping it when a pre-rebase rollback fails ([c02e72c](https://github.com/narnaud/git-loom/commit/c02e72c6d4f7eaa22b859083a97ed2e2bee4b3a7)) by @narnaud
* **commit,absorb:** restore the staged patch before deleting the state file ([ce7c312](https://github.com/narnaud/git-loom/commit/ce7c3128ee9f5fd9b0c0b6c1bd3e1b002d2e9d6d)) by @narnaud
* put staged changes back when a rebase completes ([ec6ad96](https://github.com/narnaud/git-loom/commit/ec6ad9666c054e4d069ecae0f7aec41d779cb27b)) by @dfaure-kdab
* **rebase:** don't offer `loom drop` for a fold or absorb target ([da61bb4](https://github.com/narnaud/git-loom/commit/da61bb4d85b2c29f5fb1ae3ae667b612c072f991)) by @dfaure-kdab
* **split:** stage a HEAD split from the commit, not the working tree ([279a92c](https://github.com/narnaud/git-loom/commit/279a92c9702714dd049f63a196e1b0603c77a275)) by @narnaud
* **staging:** never drop the staging set aside for a rewrite ([eb1aeac](https://github.com/narnaud/git-loom/commit/eb1aeac8517c41753939948c3d19525223afb26b)) by @narnaud
* **staging:** scope the unmerged-index hint to the paths it is about ([d63fe36](https://github.com/narnaud/git-loom/commit/d63fe36e7ce9e0a9abb8e5a833d517aa42d836fc)) by @narnaud
* **transaction:** roll back what a refused rebase already changed ([1a2e3c1](https://github.com/narnaud/git-loom/commit/1a2e3c1e5dffeb80bfaa83a114d7090faa553865)) by @narnaud


### Performance Improvements ⚡

* **tui:** read a pick's hunks on a worker, not on the loop ([b5c51e8](https://github.com/narnaud/git-loom/commit/b5c51e8a4d4bac767dd371003f4ba928fb87d698)) by @narnaud


### Changes

* **tui:** Change `Fold/unfold` to `Open/close` ([bd487de](https://github.com/narnaud/git-loom/commit/bd487defd23465aaa57f675814df37c6c44b820a)) by @narnaud


### Other

* **coverage:** add a coverage script, runnable from Windows too ([f3c860d](https://github.com/narnaud/git-loom/commit/f3c860de7a022c2917a128b48597e79e9b992234)) by @narnaud
* **deps:** bump clap from 4.6.6 to 4.6.7 ([7b3b811](https://github.com/narnaud/git-loom/commit/7b3b8116d2dc84f3e9461261306e725baca6b35c)) by @dependabot[bot]
* **release:** credit commit authors in the changelog ([23fa92a](https://github.com/narnaud/git-loom/commit/23fa92ae0c8c3518d2f41de168bdfb9344d3da30)) by @narnaud

## [0.24.0](https://github.com/narnaud/git-loom/compare/v0.23.0...v0.24.0) (2026-09-20)


### Features ✨

* **commit:** add a Gerrit Change-Id trailer to created commits ([3af8daf](https://github.com/narnaud/git-loom/commit/3af8dafbbe7fc3dcb0a9103cee60576fdde700c1))
* **core:** add a TUI mode redirecting msg prompts and messages ([db54b32](https://github.com/narnaud/git-loom/commit/db54b32cd8dd8c5ea30c0c6723a456f60393e3d4))
* **drop:** accept several file targets at once ([11cf884](https://github.com/narnaud/git-loom/commit/11cf884056af841f83fa3a003edd78ec260531ae))
* **drop:** delete the ref of a stacked inner branch ([02ee608](https://github.com/narnaud/git-loom/commit/02ee6088098657ab58a5ec84e9aeaefc08778e6b))
* **drop:** say how many commits a branch drop removes ([d0a256f](https://github.com/narnaud/git-loom/commit/d0a256f445085dd212921ad4fb2b6e4b4102e283))
* **fold:** move commits above or below another commit ([54f06bc](https://github.com/narnaud/git-loom/commit/54f06bcf2d1a6842b91d714ae7f953246f72023f))
* name new and rewritten commits by persistent ID in messages ([05e4c90](https://github.com/narnaud/git-loom/commit/05e4c9048bf9a40dcfa6ad0d69fb240cf6071077))
* **shortid:** resolve commits by persistent ID prefix or Change-Id ([81b38b2](https://github.com/narnaud/git-loom/commit/81b38b24ede3108a5d21f141934bfb249cbecefe))
* **shortid:** show persistent letter IDs for commits with a Change-Id ([b51aced](https://github.com/narnaud/git-loom/commit/b51acedd27db4e573b4761c5ae9f3cb56c1a6a46))
* **status:** configurable context depth, adjustable in the TUI ([d874eaf](https://github.com/narnaud/git-loom/commit/d874eaff4e656172d3a0e1206dfebad1957d2ef7))
* **status:** draw branches at the base above the ones with commits ([5804a9d](https://github.com/narnaud/git-loom/commit/5804a9d617e736d393cbe872c4ee5c4ee96c12a8))
* **status:** fix the commit ID column and move the hash to the end ([071def0](https://github.com/narnaud/git-loom/commit/071def009528e15e939cac12471b7f0adfeb7acd))
* **tui:** add prompt and notice popups ([44cc61c](https://github.com/narnaud/git-loom/commit/44cc61c3780bc10e38cb8f95fe3270a0d155df68))
* **tui:** drop the selection of rows a collapse hides ([d9c9062](https://github.com/narnaud/git-loom/commit/d9c90622b559ff3897244f034c1b23357eb79642))
* **tui:** drop zz and selected files, confirm in a choice menu ([9f070cd](https://github.com/narnaud/git-loom/commit/9f070cdd553996d67d466b27d69254a252ba4bfa))
* **tui:** keep a selection to one class of row ([0e65365](https://github.com/narnaud/git-loom/commit/0e6536544e79f0d03f0844d33bf42cb713b0bfdf))
* **tui:** label placeholder rows [CREATE COMMIT] / [CREATE BRANCH] ([e920674](https://github.com/narnaud/git-loom/commit/e9206749cc31f74ea4a0e8253fb119655cf3c4d8))
* **tui:** let the shell host modals and background work ([76f9780](https://github.com/narnaud/git-loom/commit/76f9780cdbb6fcf1ec5ab450c5a3b6b97979b57f))
* **tui:** log actions with their equivalent command line ([6c8347b](https://github.com/narnaud/git-loom/commit/6c8347bd7dd3f06289f3d80a277a2db9c5b23abd))
* **tui:** name a new branch in place where it will land ([1142d5a](https://github.com/narnaud/git-loom/commit/1142d5ad643ee0cd019ba47ed7e3e3f8722acbb1))
* **tui:** pick the commit's contents, then its place in the tree ([2fcb64b](https://github.com/narnaud/git-loom/commit/2fcb64b77a5fddfa7ea63c6a29c03b4695101cc6))
* **tui:** rename a branch in place from the status tree ([f10341d](https://github.com/narnaud/git-loom/commit/f10341d33c9704cf2ec307b3c162106cc2b81d20))
* **tui:** run actions without leaving the TUI ([17d3196](https://github.com/narnaud/git-loom/commit/17d3196756c8be995a1043633afd6bc0152e4aa7))


### Bug Fixes 🐞

* **fold:** fold only what the `-p` picker showed ([465541b](https://github.com/narnaud/git-loom/commit/465541b650a69839b22fcc46ee7633d3b9375c06))
* **fold:** move a picked deletion instead of breaking mid-rebase ([7d2fef7](https://github.com/narnaud/git-loom/commit/7d2fef72ad4980f52473e21bafe2639429a7357b))
* **fold:** move submodule entries through the index ([d13f46b](https://github.com/narnaud/git-loom/commit/d13f46b92deca00b68a5d81d44410f1699bca251))
* **git:** make a parked patch survive a crash ([142afc0](https://github.com/narnaud/git-loom/commit/142afc04bc6639c3376dd185d5431cf2dec2c0a6))
* **git:** park a patch that will not go back ([7953559](https://github.com/narnaud/git-loom/commit/7953559be54d96795db8a7426c3b917b8c484347))
* **git:** warn through msg, not eprintln, when a patch will not go back ([f2a1a05](https://github.com/narnaud/git-loom/commit/f2a1a05d9db5b5a44ab931fea0dc31688354819a))
* **weave:** don't refuse rewrites inside a submodule ([9ad856c](https://github.com/narnaud/git-loom/commit/9ad856cefcd6f67e2fadff3354ac91753080bd34))
* **weave:** don't rewrite the wrong commit when a replay comes out empty ([c26332c](https://github.com/narnaud/git-loom/commit/c26332cfa39cb2b26a324b388f10770e199d9696))
* **weave:** protect the commits a result names from being dropped as empty ([3d6163d](https://github.com/narnaud/git-loom/commit/3d6163dd6594e751aed025fcf62fa903f4e1ad7d))
* **weave:** say a commit is redundant instead of "replays empty" ([61256cc](https://github.com/narnaud/git-loom/commit/61256ccf887e0ab1d09e01a973f728a4eaa8e2e4))


### Documentation

* compress code comments to reduce token usage ([e75d3a2](https://github.com/narnaud/git-loom/commit/e75d3a2706a3efda256e2474293aa860787c8a27))
* **specs:** state the real Git minimum, 2.40 ([d821f5a](https://github.com/narnaud/git-loom/commit/d821f5a6090933f7dd637ad82f69a65ae0600646))
* **specs:** state the real Git minimum, 2.40 ([a492256](https://github.com/narnaud/git-loom/commit/a492256f73f603c4d1508bd0c03bff88382933c8))
* use persistent commit IDs in examples ([4503c3f](https://github.com/narnaud/git-loom/commit/4503c3f0325c83e2102943f2fab7f6d8e2d02aab))


### Changes

* **git:** drop the vacuous Result from restore_staged_patch ([2494d45](https://github.com/narnaud/git-loom/commit/2494d45d4710161356b322ad5540cd84e8aa6495))
* **git:** move patch parking out of fold into git_apply ([648c326](https://github.com/narnaud/git-loom/commit/648c3265975c5f0cb9e3b383d845fc87df737adf))


### Other

* **release:** credit commit authors in the release notes ([8f27389](https://github.com/narnaud/git-loom/commit/8f2738915a7d17524e4a2c3dd8de7f479bc4fb14))

## [0.23.0](https://github.com/narnaud/git-loom/compare/v0.22.0...v0.23.0) (2026-09-13)


### ⚠ BREAKING CHANGES

* **cli:** git options must now follow a `--`. `loom diff --stat` becomes `loom diff -- --stat`, and `loom show ab --stat` becomes `loom show ab -- --stat`.
* **fold:** `fold -c <commit>... <branch>` now fails when the branch already exists instead of warning and moving the commits onto it. Use `loom fold <commit>... <branch>` to move onto an existing branch.
* **fold,drop:** `loom drop <commit>` no longer deletes a branch whose only commit it is. The branch survives, empty, at the base it built on, matching `loom fold <commit> zz`. Removing a branch together with its commits is `loom drop <branch>`.

### Features ✨

* **cli:** forward git arguments after `--` instead of sniffing them ([a7710b7](https://github.com/narnaud/git-loom/commit/a7710b74482c6773f630cf93354c55b9b89da242))
* **commit:** add -i to commit to the integration branch ([41dfb61](https://github.com/narnaud/git-loom/commit/41dfb61a0124032dcc3626919d3487f41a265760))
* **fold:** move commits onto a branch stacked inside another ([6363e08](https://github.com/narnaud/git-loom/commit/6363e08242199c955a87acd4b852eaa3e4a1301f))
* **fold:** move several commits at once, and keep -c for creating ([727687e](https://github.com/narnaud/git-loom/commit/727687e8c769f41a265e73c326b118a151529c79))
* **push:** hint at `-f` when a push is refused ([25a55e0](https://github.com/narnaud/git-loom/commit/25a55e07f4bd5175afb3b61042ca3705619de10a))
* **push:** push stacked branches as GitHub stacked pull requests ([3a89863](https://github.com/narnaud/git-loom/commit/3a89863ce1b4394c0426dbfc4f29d398d0168db3))
* **tui:** resize the two-pane split with Ctrl-arrows ([b182254](https://github.com/narnaud/git-loom/commit/b182254cc78a8d1a53685662f0fb05d2a9c2e176))


### Bug Fixes 🐞

* **fold,drop:** keep branches emptied by removing their only commit ([537483e](https://github.com/narnaud/git-loom/commit/537483e7407ef02eca199abe745eae969d36ae4b))
* **fold:** keep uncommitted changes when a fold rolls back ([d2a6693](https://github.com/narnaud/git-loom/commit/d2a66935e14418afb37b0f8b2bc87eaf5ecd5926))
* **fold:** stop a refused fold from leaving a commit and losing staging ([d10ec9b](https://github.com/narnaud/git-loom/commit/d10ec9bfedd01442952e9cb6a4408354273eabf0))
* **git:** keep a user's gitconfig from reshaping what loom parses ([bd1cada](https://github.com/narnaud/git-loom/commit/bd1cadac55081a096406ac5a9b2dd3f2badd2724))
* **git:** suppress the editor on captured git commands ([f60b5ab](https://github.com/narnaud/git-loom/commit/f60b5abe00dc754c653e59ff78bf6307af2c70dd))
* **push:** spawn az as az.cmd instead of through cmd /C ([25c4976](https://github.com/narnaud/git-loom/commit/25c4976cbc5dbec8eafac7efe2f4d8c90795972f))
* **rebase:** don't call a resolved conflict a broken rebase ([d078e38](https://github.com/narnaud/git-loom/commit/d078e380eff7ad317bdb2242741ebe9f427e6054))
* **rebase:** stop commit.verbose from feeding the diff to commit-msg hooks ([e3bc5c8](https://github.com/narnaud/git-loom/commit/e3bc5c8302c8b21653a817585a8ac4f73d071ac8))
* **shortid:** never assign `zz` to a branch or file ([8ad4ca7](https://github.com/narnaud/git-loom/commit/8ad4ca7bd498121e825d1294379b4329a58dbf82))
* **skill:** Explain how to keep a backup of a branch before a rewrite ([ec94b39](https://github.com/narnaud/git-loom/commit/ec94b396313386461ac7562e81a6f557cedc866c))
* **test:** build the loom binary that the unit tests drive ([373e795](https://github.com/narnaud/git-loom/commit/373e7953b7db21489c2919b3e475f66b6a92c18d))
* **update:** remove branches fully merged upstream ([ea120cb](https://github.com/narnaud/git-loom/commit/ea120cbc880d15c0902d8cd5db3ab80807919765))


### Documentation

* compress AI context to reduce token usage ([60b8a76](https://github.com/narnaud/git-loom/commit/60b8a763351ef5898efa5b58617d4f0b474a8c08))
* document loom.pruneGoneBranches ([fa95cd0](https://github.com/narnaud/git-loom/commit/fa95cd0e1915640694dd722b1f8093d46187397c))


### Changes

* **push:** extract the az repository-locating arguments ([f29d85d](https://github.com/narnaud/git-loom/commit/f29d85d5997d6c951c4fe85766ccf837719a299b))
* **rebase:** share the rebase outcome triage between all three rebase runners ([062a4eb](https://github.com/narnaud/git-loom/commit/062a4ebc66f7379b96e92570002d7ad2c97bba23))
* **transaction:** rename warn_conflict_paused to warn_paused ([c309f3f](https://github.com/narnaud/git-loom/commit/c309f3f1c610c78d2924329e51eef5536ccde0c9))


### Tests

* **ci:** run the whole suite against a hostile gitconfig ([0d2e93b](https://github.com/narnaud/git-loom/commit/0d2e93b019363843c8f911bd8337323628ac6f17))


### Other

* **release:** show commit authors and a contributors list in the release notes ([5d57102](https://github.com/narnaud/git-loom/commit/5d571023fa5a862a27f8d66d30064bb69968d1ce))
* silence clippy's nonminimal_bool in the TUI detection ([4271599](https://github.com/narnaud/git-loom/commit/4271599167cb2bcb7f93c3c3963df8a277dc993a))

## [0.22.0](https://github.com/narnaud/git-loom/compare/v0.21.0...v0.22.0) (2026-09-06)


### Features ✨

* **abort:** abort a rebase left behind with no loom state ([b4c590c](https://github.com/narnaud/git-loom/commit/b4c590cc08e08751e83f46f09922d7814ed3017c))
* **agent:** Add completion for the agent command ([d8e9d4a](https://github.com/narnaud/git-loom/commit/d8e9d4a8c3d1eab34c5b23496f68b313eb15c95d))
* **agent:** tell agents when their installed skill is stale ([cb1da4b](https://github.com/narnaud/git-loom/commit/cb1da4bd838dfd083c6bf4efb92d3a81e9d89097))
* **push:** add --force to override the force-with-lease check ([c959cea](https://github.com/narnaud/git-loom/commit/c959ceaf2afe46545a45ba19237847074ab8e37e))
* **reword:** pause on conflict instead of aborting ([350891e](https://github.com/narnaud/git-loom/commit/350891e70f3dbb8ee03236ff2685f3d683bff73b))
* **tui:** add interactive status TUI ([458b39c](https://github.com/narnaud/git-loom/commit/458b39c6a6431f392bdd78eec8e443819b5497fc))
* **worktree:** refuse to rewrite a branch checked out in another worktree ([f3a697a](https://github.com/narnaud/git-loom/commit/f3a697ad2f91286cb85adc3f25838169478748d6))


### Bug Fixes 🐞

* **abort:** don't roll back on top of a rebase that failed to abort ([5345bdf](https://github.com/narnaud/git-loom/commit/5345bdf4547cc866a75785ef590e1c489e085b1c))
* **abort:** say what a stateless continue/abort actually did ([b18624d](https://github.com/narnaud/git-loom/commit/b18624d763efd8f285899d1f6f54987d2b75f15a))
* **continue:** stop reporting a paused rebase as completed ([2ba54d3](https://github.com/narnaud/git-loom/commit/2ba54d3935453178ff2254e4c81121d4dda7f875))
* **drop:** refuse to drop a branch stacked inside another ([8b23ec5](https://github.com/narnaud/git-loom/commit/8b23ec535df7bee795d8a0ffe9f02953570f51b6))
* **fold:** accept a file whose deletion is already staged ([a4169f9](https://github.com/narnaud/git-loom/commit/a4169f9ec072b655d2072455de3c239af4dc623c))
* **rebase:** report honestly when the automatic abort fails ([ae3a7c9](https://github.com/narnaud/git-loom/commit/ae3a7c9e283ea998dbe98f150e5dc24854c3fe18))
* **rebase:** stop calling every stopped rebase a conflict ([d62be1a](https://github.com/narnaud/git-loom/commit/d62be1a75449f4701b7d2ff22356a0768a17aef7))
* **reword:** silence git commit summary in the editor path ([45b8aea](https://github.com/narnaud/git-loom/commit/45b8aeaae8000651cdebbee744002699a2b86012))
* **status:** report a paused rebase instead of a detached HEAD ([3df1abc](https://github.com/narnaud/git-loom/commit/3df1abcee2f90998737ea7b94933da2902c57aff))
* **update:** don't prune tags when fetching the fork push remote ([747a6f8](https://github.com/narnaud/git-loom/commit/747a6f828eae20d05506f16d9a23396fe3257563))
* **weave:** keep the weave when a branch lands upstream ([2be543c](https://github.com/narnaud/git-loom/commit/2be543cb8cb1566dd9e2e19042c6c937371364b6))


### Documentation

* **agent:** restrict zz to uncommitting in the skill ([11c7497](https://github.com/narnaud/git-loom/commit/11c7497b27a325eba6451ea1a0fced6114d13798))


### Tests

* **integration:** remove every scratch dir, not just the last one ([68b582d](https://github.com/narnaud/git-loom/commit/68b582d4755738f0cd0f3c73b45fdda6c0a78d4b))


### Other

* **deps:** update git2 to 0.21 ([848f268](https://github.com/narnaud/git-loom/commit/848f26878a0990bb3ac10e9699143293c3a3f192))

## [0.21.0](https://github.com/narnaud/git-loom/compare/v0.20.1...v0.21.0) (2026-08-30)


### Features ✨

* **agent:** add agent init to install the Claude skill ([c22c3d9](https://github.com/narnaud/git-loom/commit/c22c3d928f0369712a00949d182c9d9f8e31b996))
* **cli:** add agent mode for machine-readable output ([3862748](https://github.com/narnaud/git-loom/commit/3862748d55245b1fa6265855e3df5169e2d9599f))
* **cli:** pass unknown options through to git show and git diff ([83e4e5e](https://github.com/narnaud/git-loom/commit/83e4e5e495136b02bbe4261ecd65073d879dbd01))
* **completions:** cover every command and its flags ([1a4884f](https://github.com/narnaud/git-loom/commit/1a4884f1ce7c8fbd14fc73c9137406b98085d50f))
* **push:** ask to confirm suspected Gerrit remotes ([6ec0ca8](https://github.com/narnaud/git-loom/commit/6ec0ca873f1d503560aa7cdb32270ae12b10e2c5))
* **show:** show all the commits a branch owns, not just its tip ([5abefd6](https://github.com/narnaud/git-loom/commit/5abefd6fb615cd4bce422cdbc5cb7ab6e194a76c))


### Bug Fixes 🐞

* **agent:** emit the JSON status from every exit path ([7e23c60](https://github.com/narnaud/git-loom/commit/7e23c6047794d6f35164981a2e7a48aa51701c10))
* **agent:** stop the paused status from repeating itself ([3f19769](https://github.com/narnaud/git-loom/commit/3f1976945824487c43d43a5e9d2d392906f9f898))
* **agent:** stop the skill from telling agents to stage with loom add ([26d537f](https://github.com/narnaud/git-loom/commit/26d537f36e21b75dc5904b25d69b746e9dcca5ce))
* **cli:** tell the user what to do when a paused state has no rebase ([0ab8bd8](https://github.com/narnaud/git-loom/commit/0ab8bd89f6c7efa45a3b3774299a63594caafb1e))
* **help:** make the grouped help respect --no-color and light terminals ([bc4b8a8](https://github.com/narnaud/git-loom/commit/bc4b8a869b478b7653b58578e82b5e505ba4aec3))


### Documentation

* add the agent integration spec ([5e6c35f](https://github.com/narnaud/git-loom/commit/5e6c35f1546d30f5a8ddad9d15ed0e75f8281dfb))
* **agent:** correct spec examples that drifted from the code ([91db764](https://github.com/narnaud/git-loom/commit/91db76436cc855c2757eef80a7318c49a58576fd))
* document the agent command and agent mode ([c243dc6](https://github.com/narnaud/git-loom/commit/c243dc6c8fca54522570b6d5d097292c354f5bd2))
* Update commit documentation and spec ([141d9bc](https://github.com/narnaud/git-loom/commit/141d9bc300f2248db844de65ca4b7e80c3d52e4c))


### Tests

* **agent:** add the agent-mode integration test ([8959307](https://github.com/narnaud/git-loom/commit/89593072d43d9ca7ebaf6a7057a773cb4cd80e88))

## [0.20.1](https://github.com/narnaud/git-loom/compare/v0.20.0...v0.20.1) (2026-08-14)


### Bug Fixes 🐞

* **drop:** fail loudly for commits outside upstream..HEAD ([71991af](https://github.com/narnaud/git-loom/commit/71991af72b5048953717c0bb83424670c418ae88))


### Documentation

* Add `-p` for commit, fold and split in the help ([7288a63](https://github.com/narnaud/git-loom/commit/7288a6355ec3ee0fa5ad1224aeecaec550920f4b))


### Other

* **deps:** bump clap from 4.6.5 to 4.6.6 ([af7cb76](https://github.com/narnaud/git-loom/commit/af7cb76ce3cb0620e6a6aab26a6e50a910939fc5))

## [0.20.0](https://github.com/narnaud/git-loom/compare/v0.19.0...v0.20.0) (2026-08-10)


### Features ✨

* **fold:** support multiple commits with --create ([f6a636a](https://github.com/narnaud/git-loom/commit/f6a636a8995fd4e9705467cff19bebb381fed96b))
* **paths:** accept absolute file paths like git ([4eeb8be](https://github.com/narnaud/git-loom/commit/4eeb8be764e996cc4b478cd1ba367d94a10a8b16))
* **pull:** show whether anything was pulled ([1bc9ed1](https://github.com/narnaud/git-loom/commit/1bc9ed1b9c0fef98dcb8e725360081002a1ae856))
* **push:** support GitLab and surface server MR/PR links ([38acd1e](https://github.com/narnaud/git-loom/commit/38acd1e90c8ca0dd4d1080915a38f38013b7ab49))
* **show:** default to HEAD when no target given ([291d857](https://github.com/narnaud/git-loom/commit/291d85735eef4c91acdebb5cacdec37182329e9d))
* **update:** add loom.pruneGoneBranches config to auto-remove gone-upstream branches ([acde3ee](https://github.com/narnaud/git-loom/commit/acde3ee7f243b0935996a670216876661ea95226))
* **update:** show tip sha when pruning gone-upstream branches ([2f2754b](https://github.com/narnaud/git-loom/commit/2f2754b868cb1478f5cf2f244c42445223eaaba2))


### Bug Fixes 🐞

* **azure:** pass --project and --repository so PR creation works with SSH remotes ([3d9981e](https://github.com/narnaud/git-loom/commit/3d9981e38054c04264a3bafc7d5cc7e144864293))
* **branch:** merge local branches whose name contains a slash ([b094bd4](https://github.com/narnaud/git-loom/commit/b094bd455fcddfda300eab3031702161fb80993e))
* **branch:** run check-ref-format in a workdir to fix flaky validation ([9a04c31](https://github.com/narnaud/git-loom/commit/9a04c31f6c0b2b14efba97c27ebfa59c743a37ec))
* **fold:** capture git rebase --continue output instead of leaking it ([fd815f2](https://github.com/narnaud/git-loom/commit/fd815f24cd00eadab141c41d72e1e67e26a68007)), closes [#159](https://github.com/narnaud/git-loom/issues/159)
* **push:** don't set a Gerrit topic from the local branch name ([990460c](https://github.com/narnaud/git-loom/commit/990460c84540b0bd4e2a909c57e2b7bb80b04e13)), closes [#178](https://github.com/narnaud/git-loom/issues/178)
* **show:** default to the top-of-status commit, not raw HEAD ([8a23334](https://github.com/narnaud/git-loom/commit/8a23334d27e7587716b8ae383e3e72327c7764ca))
* **trace:** keep stderr for successful commands ([4fff836](https://github.com/narnaud/git-loom/commit/4fff83636f41d64f7dd63752b4b5978607aa6fc3))
* **update:** fetch the push remote too, so gone branches are detected ([de502fb](https://github.com/narnaud/git-loom/commit/de502fb6f6d8ab6247243b47f4b7041dec007cde))


### Tests

* **fold:** assert continue_rebase records output to trace ([c7ab007](https://github.com/narnaud/git-loom/commit/c7ab007daf41559cad7355cd66edf8fd5b02d200))


### Other

* **deps:** bump actions/checkout from 6 to 7 ([5a4a5c1](https://github.com/narnaud/git-loom/commit/5a4a5c1458d89ee090c9f5b6240fca2851c776ca))
* **deps:** bump actions/setup-python from 6 to 7 ([f8259e4](https://github.com/narnaud/git-loom/commit/f8259e49334398240e9103a6bd05116381839012))
* **deps:** bump anyhow from 1.0.102 to 1.0.103 ([0d38c73](https://github.com/narnaud/git-loom/commit/0d38c73952d89932a5b129669adfaa53b5885e94))
* **deps:** bump anyhow from 1.0.103 to 1.0.104 ([0aa2e74](https://github.com/narnaud/git-loom/commit/0aa2e74fea7d74ba6e05fb04a68f9d1d8bfdb99c))
* **deps:** bump clap from 4.6.1 to 4.6.4 ([fab1937](https://github.com/narnaud/git-loom/commit/fab1937b1e8b912fd6bfc907d326b5999514024f))
* **deps:** bump clap from 4.6.4 to 4.6.5 ([e3186f1](https://github.com/narnaud/git-loom/commit/e3186f1a8671257a99f28954ec1ffce6e1d48a90))
* **deps:** bump ratatui from 0.30.1 to 0.30.2 ([e7472c1](https://github.com/narnaud/git-loom/commit/e7472c19684370cf0293adc4d5b8ec1236a6292e))
* **deps:** bump serde from 1.0.228 to 1.0.229 ([2589767](https://github.com/narnaud/git-loom/commit/25897675892144c61209c966068f5595cadf9dff))
* **deps:** bump serde_json from 1.0.150 to 1.0.151 ([9401da2](https://github.com/narnaud/git-loom/commit/9401da291ab57729ec2a5de2ef1755a12b984074))

## [0.19.0](https://github.com/narnaud/git-loom/compare/v0.18.0...v0.19.0) (2026-06-21)


### Features ✨

* **diff:** add --staged and --all flags to match git diff ([67097fb](https://github.com/narnaud/git-loom/commit/67097fba60b7567c2e75ed768907c67ef91a16fd))


### Bug Fixes 🐞

* fix clippy warnings ([bfb02f7](https://github.com/narnaud/git-loom/commit/bfb02f7359caf85ee147db95a7c5489e5264b27e))


### Other

* **deps:** bump actions/upload-pages-artifact from 4 to 5 ([d23c35f](https://github.com/narnaud/git-loom/commit/d23c35f3b519d88207ad4431c46ae5d0fe2012db))
* **deps:** bump chrono from 0.4.44 to 0.4.45 ([49aad54](https://github.com/narnaud/git-loom/commit/49aad54a702e90991f0f45375e8249496329d6d2))
* **deps:** bump clap from 4.6.0 to 4.6.1 ([02fc950](https://github.com/narnaud/git-loom/commit/02fc950c2864f00537b5d0673230dabd626998d4))
* **deps:** bump googleapis/release-please-action from 4 to 5 ([6adf5d4](https://github.com/narnaud/git-loom/commit/6adf5d450721016ca8e9f9af34aa4fd40dbf7010))
* **deps:** bump ratatui from 0.30.0 to 0.30.1 ([be4f4e9](https://github.com/narnaud/git-loom/commit/be4f4e93cdbb9ef7a43b2c03126f4a64d930016b))
* **deps:** bump serde_json from 1.0.149 to 1.0.150 ([de53f89](https://github.com/narnaud/git-loom/commit/de53f89956917d1d16d08a52cf2bbdd3cc0f2ed1))
* **deps:** bump softprops/action-gh-release from 2 to 3 ([5dfe9ea](https://github.com/narnaud/git-loom/commit/5dfe9eaf01e7b613ccd9ae5088875bc5838c1b58))

## [0.18.0](https://github.com/narnaud/git-loom/compare/v0.17.0...v0.18.0) (2026-04-12)


### Features ✨

* add commit-based hunk picker for split/fold -p workflows ([bf2f061](https://github.com/narnaud/git-loom/commit/bf2f061e40ad44513b59e9170f7f8fd26216745c))
* add mouse support to hunk selector TUI ([aabb358](https://github.com/narnaud/git-loom/commit/aabb3584d467611f570e976743cb8a157a1edb17))
* add scrollbar to file list and diff pane in hunk selector ([500c094](https://github.com/narnaud/git-loom/commit/500c0945c5e61de192551b03056b45dca10196ac))
* implement fold -p &lt;c1&gt; &lt;c2&gt; and fold -p &lt;c&gt; zz ([3bc9286](https://github.com/narnaud/git-loom/commit/3bc9286b33cea80a7919fe9a9ac89c0d7e76f046))
* implement split -p for hunk-level commit splitting ([eb0e0c3](https://github.com/narnaud/git-loom/commit/eb0e0c34c52df3f3d41c3f71aa6823cfaee69bc2))


### Bug Fixes 🐞

* fold -p &lt;commit&gt; was folding whole file instead of selected hunks ([fa557e5](https://github.com/narnaud/git-loom/commit/fa557e5ceaf2633fa600b072355e9253f1ef48de))
* remove trace hint in error ([29106ad](https://github.com/narnaud/git-loom/commit/29106ad6c355723f27a0aa76dead6dc100207588))


### Documentation

* add hunk selection guide and update add command docs ([d364255](https://github.com/narnaud/git-loom/commit/d3642552ecd06ebc4b11148ec174c88acc746d5d))
* update fold and split specs to document hunk-level -p mode ([81b2473](https://github.com/narnaud/git-loom/commit/81b24737c91dfb91c20a2abda69bf4b07a7274f6))


### Changes

* simplify absorb.rs ([ae49eae](https://github.com/narnaud/git-loom/commit/ae49eae751e35a524f1c69498307028fb9b44171))
* simplify commit.rs, consolidate shared helpers ([e984957](https://github.com/narnaud/git-loom/commit/e98495778796d3ecf1cd2006d835945983779fdf))
* simplify drop.rs, use confirm_or_bail helper and commit_subject ([bbd67c4](https://github.com/narnaud/git-loom/commit/bbd67c40398c5875fec720f2b819bc0dc0911342))
* simplify fold/split/staging code ([db70a1d](https://github.com/narnaud/git-loom/commit/db70a1d422d2c6b1e591aea5c72c669a01621171))
* simplify push.rs, merge find_remote calls, consolidate push message ([adac68a](https://github.com/narnaud/git-loom/commit/adac68aa7eb950eae7885fa6e0779b2cb76c3190))
* simplify split.rs ([26870f7](https://github.com/narnaud/git-loom/commit/26870f7bd08bcf46d87ac289ca9a883910a111eb))
* small cleanup on fold ([da21973](https://github.com/narnaud/git-loom/commit/da219738b3a12df736b2c07285430a38f8c91404))


### Other

* add consistency in the cancellation and error messages ([c055984](https://github.com/narnaud/git-loom/commit/c055984514a0b2862fb08b36c7b93063ce6325dd))

## [0.17.0](https://github.com/narnaud/git-loom/compare/v0.16.1...v0.17.0) (2026-03-29)


### Features ✨

* add -p flag to commit and fold for interactive hunk picking ([a3123ee](https://github.com/narnaud/git-loom/commit/a3123eef4700b839268662919790e57423b87d36))
* add files argument to split command ([ae2a832](https://github.com/narnaud/git-loom/commit/ae2a832f17c51799b0ab51e24760c49ea6c638bc)), closes [#102](https://github.com/narnaud/git-loom/issues/102)
* Added `loom add` subcommand that stages files like git ([b652920](https://github.com/narnaud/git-loom/commit/b652920ca78383b9a5bee5c6cf673767594bfc78))
* hint users to run loom trace on error; document stderr convention ([dbf9a31](https://github.com/narnaud/git-loom/commit/dbf9a314b32e609c69527bbd771a0c81b70976e1))
* implement TUI for hunks selection ([f4a5f46](https://github.com/narnaud/git-loom/commit/f4a5f46ecd7120ad97a7a9e2171526a7760bff9d))
* **switch:** add loom switch command for testing branches without weaving ([fc4c4a3](https://github.com/narnaud/git-loom/commit/fc4c4a3130ae95df30c02bbe1d305867c4275967))


### Bug Fixes 🐞

* **absorb:** use locale-independent binary file detection ([d0d8e0e](https://github.com/narnaud/git-loom/commit/d0d8e0e6bfe5aeb02acb024ec75ca566a462059d))
* **absorb:** use standard autosquash fixup message format ([bd09cd0](https://github.com/narnaud/git-loom/commit/bd09cd06600bc412ac26bf3c474737a1eb4f0b40))
* add cycle guards to all unbounded commit graph walks ([5d39b4d](https://github.com/narnaud/git-loom/commit/5d39b4dd7b92e92fbd13099d3027bb1d58231c1d))
* **git:** replace deprecated DateTime::&lt;Utc&gt;::from_timestamp with DateTime::from_timestamp ([50d469e](https://github.com/narnaud/git-loom/commit/50d469e6ac3f388e6cea6e2d33090578eedbc87e))
* **update:** use short_hash() helper instead of hardcoded [..7] slice ([ef65e94](https://github.com/narnaud/git-loom/commit/ef65e94ddba8b8771d33582fa5887d7b0b1d800d))


### Documentation

* add documentation for add command ([71001ce](https://github.com/narnaud/git-loom/commit/71001ceb8d4c938772992aa78aa2ccab634fdc7a))
* use git loom for commands, git-loom for product name ([7a8ca7a](https://github.com/narnaud/git-loom/commit/7a8ca7a4f1178253ae42bacc0d645e22a00bed36))


### Changes

* add a commit_subject method and use it when needed ([14d3370](https://github.com/narnaud/git-loom/commit/14d3370ac9a918d284acdd1f794b9a279cb1f81c))
* Extract hunk handling into diff.rs for reusability ([3d48c7c](https://github.com/narnaud/git-loom/commit/3d48c7c4238312c6508fe1feeb5e6c6dec21501a))
* extract hunk picker pipeline into core/staging.rs ([d062b18](https://github.com/narnaud/git-loom/commit/d062b18e07f55f2dc10d405379e06693a1584060))
* **git_commands:** extract git_diff and git_apply modules, flatten submodule API ([d6410b1](https://github.com/narnaud/git-loom/commit/d6410b17b6b231beb6fb3ea73892336355ae16ac))
* move core modules into core/ and rename git_commands to git ([911ff76](https://github.com/narnaud/git-loom/commit/911ff76742836a7fdfeaaae08e525e84bd4ce898))
* trace and transaction continue/abort follow the same patterns as other commands in main ([a15f346](https://github.com/narnaud/git-loom/commit/a15f34610238e61258a88b0fadd55c482c5a9e72))


### Other

* add ratatui/crossterm ([f04cc67](https://github.com/narnaud/git-loom/commit/f04cc671747e0b615c1e524fc7f79078a82e5446))
* **deps:** bump actions/deploy-pages from 4 to 5 ([10a80af](https://github.com/narnaud/git-loom/commit/10a80afefd8805e2d18dcb8b402c8d283e201aff))
* **deps:** bump terminal_size from 0.4.3 to 0.4.4 ([526ef1a](https://github.com/narnaud/git-loom/commit/526ef1aa71b28397e5b096516edeb314921040ea))

## [0.16.1](https://github.com/narnaud/git-loom/compare/v0.16.0...v0.16.1) (2026-03-26)


### Bug Fixes 🐞

* Clippy needless borrows and correct run_git comment ([7889dbd](https://github.com/narnaud/git-loom/commit/7889dbdb4d261851e81cc6a82ad5c72b43deb03f))
* distinguish conflicts from generic failures in run_rebase ([4fb9670](https://github.com/narnaud/git-loom/commit/4fb9670ed4c04c7fd967b702fc98eba4dc5fffea))
* handle RebaseOutcome::Conflicted in branch new and unmerge ([3a1680f](https://github.com/narnaud/git-loom/commit/3a1680fc36d0c872aa2ac53132abb80f8b994c19))
* improve robustness in fold, transaction, and weave ([b81f38e](https://github.com/narnaud/git-loom/commit/b81f38e35cddf5bc52f2baf83c056b47198f5461))
* **merge:** handle conflicts in loom branch merge with continue/abort support ([1cc14b6](https://github.com/narnaud/git-loom/commit/1cc14b6c72317e24f0e6826e9e91bd8787bc7ef3))
* prevent data loss in split, commit, reword, and fold commands ([a4ce587](https://github.com/narnaud/git-loom/commit/a4ce587ebeee91e30e0c166ac699fae113de37be))
* **push:** fix Azure DevOps PR creation on Windows ([c9fb030](https://github.com/narnaud/git-loom/commit/c9fb030c13af5ba13ca6913109937c4b81b0c0d2))
* **shortid:** only avoid exact ID collisions, not shared first letters ([0b5d8d5](https://github.com/narnaud/git-loom/commit/0b5d8d5a32bb8d831bc32842702c57c75b47feae))
* **trace:** append abort/continue to the originating command trace ([22561a4](https://github.com/narnaud/git-loom/commit/22561a4cf4ee3367ed5bae465d3842338aef5203))
* **update:** handle inverted merge parent ordering in weave topology ([cce12a9](https://github.com/narnaud/git-loom/commit/cce12a97cdaff97d0be3a1e55d338003ec3d9b3d))
* **update:** use consistent diff engine for patch-ID matching ([e98d4f2](https://github.com/narnaud/git-loom/commit/e98d4f22443fe7f454342bed6f3e32549ed78902))
* **update:** use weave-based rebase to prevent upstream commits leaking into feature branches ([7069d5c](https://github.com/narnaud/git-loom/commit/7069d5cf3d34d1656aa30011bd9e0f5ed83459ce))


### Performance Improvements ⚡

* **update:** replace patch-ID pipeline with git cherry for cherry-pick detection ([daa6eae](https://github.com/narnaud/git-loom/commit/daa6eaeb55faaf521d81aab7512583ace00b5a01))


### Documentation

* update branch and update specs and command docs ([83291b9](https://github.com/narnaud/git-loom/commit/83291b958c08355c0f4f805bda4f535f245b8e36))


### Changes

* replace raw git calls with run_git_stdout ([c626733](https://github.com/narnaud/git-loom/commit/c626733ef8dcb839e1e17f70a6dde9a5193a0d17))

## [0.16.0](https://github.com/narnaud/git-loom/compare/v0.15.1...v0.16.0) (2026-03-21)


### Features ✨

* **continue-abort:** add completion ([abd4be4](https://github.com/narnaud/git-loom/commit/abd4be412215a4a3761b908f5f9abcfa0289c7de))
* **continue-abort:** infrastructure for conflict pause/resume (phases 1-2) ([fbed373](https://github.com/narnaud/git-loom/commit/fbed373defe28559b14f2508acd253eaa84b49e5))
* **continue-abort:** wire pause/resume into all resumable commands (phases 3-4) ([7318793](https://github.com/narnaud/git-loom/commit/7318793516b21a1b04061bfcf5106e4f7005691b))
* **diff:** add loom diff command with short ID support ([53c3e3c](https://github.com/narnaud/git-loom/commit/53c3e3cfb2130c6a73e68d0d790e7ab757245be7))
* **swap:** add completion for swap ([7436636](https://github.com/narnaud/git-loom/commit/74366363c264ee6f796fb5b52c838582290c2a81))
* **swap:** add swap command to reorder commits or branches ([1b697d0](https://github.com/narnaud/git-loom/commit/1b697d0b4d5011b5dfc25ae9f458afa0ecdd18d2))
* **swap:** remove branch swapping ([18b5c48](https://github.com/narnaud/git-loom/commit/18b5c485ff1707d050e446d5208cfae192454cb1))


### Bug Fixes 🐞

* **absorb:** restore pre-absorb HEAD on abort via reset_hard_to ([db8889a](https://github.com/narnaud/git-loom/commit/db8889a24831ead8676b3aa71f190fc0273ccd3b))
* **docs:** preserve existing docs when deploying stable or latest ([8d4193b](https://github.com/narnaud/git-loom/commit/8d4193bb96ae72661e16af304156d4f9e130d3af))
* **status:** compute short IDs before hiding branches for stability ([534d22c](https://github.com/narnaud/git-loom/commit/534d22c4e1c0ad9df9988eeaae46c77cc18c9238))
* suppress editor on git rebase --continue ([a2f85be](https://github.com/narnaud/git-loom/commit/a2f85beec2442274c7d0aa86788e709d0c8dc6f3))
* **weave:** place merge commits before loose picks, not at HEAD ([b2f3e9f](https://github.com/narnaud/git-loom/commit/b2f3e9ff6683d3cb81f25a6f3fd8f34245fbcaf5))


### Documentation

* **continue-abort:** document loom continue and loom abort ([22c4eaf](https://github.com/narnaud/git-loom/commit/22c4eaf849e4b77d399b5943caa8a3153350a8e4))
* **continue-abort:** inform the user he can remove the state file ([31c9d9b](https://github.com/narnaud/git-loom/commit/31c9d9b5ffc4fbeccf06551a1338db497b795137))
* **diff:** add spec and user docs for loom diff command ([f1c933c](https://github.com/narnaud/git-loom/commit/f1c933cd89bc1b069086f7ca6674c420e01f5816))
* **guides:** add conflict resolution guide ([a33c015](https://github.com/narnaud/git-loom/commit/a33c015e4ac3af35d77dc7b92c024d66e7fae343))
* only update docs on release, have the main doc on /latest ([f8b43a6](https://github.com/narnaud/git-loom/commit/f8b43a6a78995d7e765b80cf3f5243e0abdaee30))
* rework documentation deployment ([a5fe772](https://github.com/narnaud/git-loom/commit/a5fe772145f62587c89851f369d36598e7f05768))
* **swap:** add spec 015 for swap command ([21a96e2](https://github.com/narnaud/git-loom/commit/21a96e23f0379659182b2ec70a583f641a9d3516))
* **swap:** add swap command documentation ([01bd3e8](https://github.com/narnaud/git-loom/commit/01bd3e83ee84e706e38043378e4c689e91c35903))
* update command list ([8daa5d6](https://github.com/narnaud/git-loom/commit/8daa5d68c69057559c5ec3d79669b7dcc55f3396))


### Changes

* **absorb:** split run() and extract rollback_pre_rebase() ([8658fe5](https://github.com/narnaud/git-loom/commit/8658fe5e77adf788c0e2eb51659f6e59eb518c2f))
* **continue-abort:** add aliases `c` and `a` for continue and abort ([09e5c43](https://github.com/narnaud/git-loom/commit/09e5c437bbc354690c3b5d773cb1e56f19d8439c))
* deduplicate conflict warning and restore_staged helpers ([c05636e](https://github.com/narnaud/git-loom/commit/c05636e2410f25c2633a8f6380de1dc58432d02e))
* **tests:** extract commit_sid_from_status and branch_sid_from_status helpers ([f2e2a4e](https://github.com/narnaud/git-loom/commit/f2e2a4edf81012c3ce4772b43dc3a0bb2d881d56))
* **transaction:** simplify Rollback — trust git rebase --abort for refs ([993db36](https://github.com/narnaud/git-loom/commit/993db365f622a855cfdd1c309cf950c84187d1d1))
* **update:** consistency with other commands, remove unused argument ([779f587](https://github.com/narnaud/git-loom/commit/779f5871a92e396d9496bdbb4ae2a63a5f08b3e4))
* **update:** force delete branches with gone upstream ([7027142](https://github.com/narnaud/git-loom/commit/7027142bf3b858372cc38efbf7f332fc58ee2881))


### Tests

* **abort:** add working-state preservation tests for all transaction commands ([4168a43](https://github.com/narnaud/git-loom/commit/4168a4313bd8c4ed29592c435f309394685b9072))
* **absorb:** add integration tests ([8545b6c](https://github.com/narnaud/git-loom/commit/8545b6c8878e5ac96afd5b70b60a08bee9a5da6d))
* add bash integration test suite for the final binary ([021012c](https://github.com/narnaud/git-loom/commit/021012cda71d834586eb7509c2a4c53f0b88d004))
* add describe calls to all integration test files ([01c553f](https://github.com/narnaud/git-loom/commit/01c553fb7924a81b90dadb6857527187e5a8de4a))
* add integration tests for gl init ([9774f2c](https://github.com/narnaud/git-loom/commit/9774f2c02b02170a246abfba5d4666135505aa30))
* **branch:** expand integration tests with comprehensive coverage ([3a378e5](https://github.com/narnaud/git-loom/commit/3a378e541080e93218846f6bce7b37302475f2e3))
* **commit:** add integration tests ([a4f5e59](https://github.com/narnaud/git-loom/commit/a4f5e5925470729f1ce78d38dd1c75be1fa1e1f5))
* **continue-abort:** add integration tests for continue/abort flow ([a0ca291](https://github.com/narnaud/git-loom/commit/a0ca2911b59ab50c6592692f8becb684f936ab59))
* **drop:** add comprehensive integration tests; fix spec error message ([277e471](https://github.com/narnaud/git-loom/commit/277e471d878dfb46aa0092c0f56f1103607f7c13))
* **fold:** add integration tests ([5c644fa](https://github.com/narnaud/git-loom/commit/5c644fad48257530335e7ce7e813bbac534c3844))
* **integration:** add real conflict continue/abort tests for commit, fold, drop, absorb ([3b6e983](https://github.com/narnaud/git-loom/commit/3b6e98394c85c3222758de53494105b463cf4403))
* **integration:** add swap integration tests and fix CRLF warning ([c737988](https://github.com/narnaud/git-loom/commit/c737988077020dbe8c442e4934308e8a04271265))
* **reword:** expand integration tests with comprehensive coverage ([c9e41ce](https://github.com/narnaud/git-loom/commit/c9e41ceb3d9770bc12011f404de7c4c859f97b58))
* **show:** add integration tests ([e40927b](https://github.com/narnaud/git-loom/commit/e40927b4b698b952d1f542e51a1d58fcf1f5c53e))
* **split:** add integration tests ([53706da](https://github.com/narnaud/git-loom/commit/53706da7d4087e38dac36cced938f6c3937a691d))
* **status:** comprehensive integration tests for gl status ([f77dae1](https://github.com/narnaud/git-loom/commit/f77dae1e4c9bbbc7a93ecf6cd98d0cc958798697))
* **update:** add integration tests ([74440ca](https://github.com/narnaud/git-loom/commit/74440caafe20d490998ecdfefb40479c3ea05395))


### Other

* **claude:** add more permissions ([788d81d](https://github.com/narnaud/git-loom/commit/788d81d0f4088afee458d82b4d84bf0ea0ced8f5))
* **claude:** add update-docs skill for creating and updating command docs ([6c79ab6](https://github.com/narnaud/git-loom/commit/6c79ab6d7eba5fafd4070cdd4752cf0ad4dc81b8))
* **claude:** add write-integration-tests skill ([2ebe2a2](https://github.com/narnaud/git-loom/commit/2ebe2a2bf51b77b26826ebdd643c6a40799dba2c))
* **claude:** add write-spec skill for creating and updating specs ([9eca3a4](https://github.com/narnaud/git-loom/commit/9eca3a443dbc42fd682327985faa235b92f8bd8e))
* **claude:** update update-docs skill to always update command list ([b22ca66](https://github.com/narnaud/git-loom/commit/b22ca66430c3d4569779c3f5a895b5f0b858e9a5))
* **deps:** bump clap from 4.5.60 to 4.6.0 ([3bac005](https://github.com/narnaud/git-loom/commit/3bac005dd9bd733e4f24fd0119fbd32a4ee361d5))

## [0.15.1](https://github.com/narnaud/git-loom/compare/v0.15.0...v0.15.1) (2026-03-15)


### Bug Fixes 🐞

* **fold:** fix folding on branch, add an integration test ([7f6c514](https://github.com/narnaud/git-loom/commit/7f6c5145dd963487368e54428dba9135902adb42))

## [0.15.0](https://github.com/narnaud/git-loom/compare/v0.14.0...v0.15.0) (2026-03-14)


### Features ✨

* **absorb:** absorb chunks instead of full files ([bdb27e3](https://github.com/narnaud/git-loom/commit/bdb27e3648370fa5a5ce6412e8b7b58c3c2a4707)), closes [#48](https://github.com/narnaud/git-loom/issues/48)
* add centralized resolve_arg() and migrate all callers ([df8b365](https://github.com/narnaud/git-loom/commit/df8b3654960f13fcd86226eaf3aced08b62de017))
* **branch:** add subcommands (new, merge, unmerge) ([1b1f8f6](https://github.com/narnaud/git-loom/commit/1b1f8f6a186719bc15686b3970f6c54342a43b43))
* **fold:** allow folding staged files with single-arg `loom fold <target>` ([16997ef](https://github.com/narnaud/git-loom/commit/16997ef187cabbbe988e7a2a75ba76640ab567b7))


### Bug Fixes 🐞

* **commit,fold,absorb:** isolate staged files when explicit paths are given ([043a2f8](https://github.com/narnaud/git-loom/commit/043a2f8a677deecc635cd7b7e1e70e12d610cb6e))
* **commit:** accept staged renames and typechanges as valid changes ([02d9fad](https://github.com/narnaud/git-loom/commit/02d9fad1380375558a3d31c99d15886eb06cc9d6))
* **commit:** only delete newly-created branches on rollback ([056d220](https://github.com/narnaud/git-loom/commit/056d2200f9427e20bd0ee54ab66c37a325faefdc))
* **drop:** skip unnecessary rebase for non-woven co-located branch drop ([ddec730](https://github.com/narnaud/git-loom/commit/ddec7308c57826b2059e1caad02001730d563386))
* **drop:** support filenames, paths, and directories as targets ([d7aff5f](https://github.com/narnaud/git-loom/commit/d7aff5f402d5f34d53de006d2249f2567a2e3a5c))
* **fold:** reject moving commits to out-of-scope branches ([a96a90b](https://github.com/narnaud/git-loom/commit/a96a90b081799e64c5e4964443680f6102f7b860))
* **fold:** restore branch refs in non-HEAD uncommit rollback paths ([54f3b9d](https://github.com/narnaud/git-loom/commit/54f3b9d370a62505611b385e7c23ba9f73d13c1f))
* **git:** fix index status precedence in get_working_changes ([07b476e](https://github.com/narnaud/git-loom/commit/07b476ed4b5c4e0cacfbd4ff6aaf35c0bc0c5391))
* **git:** warn on partial failures in restore_branch_refs ([5da62cb](https://github.com/narnaud/git-loom/commit/5da62cb2896fc064173c5173c10b6a741e58e2df))
* **main:** correct stale comment about logging exclusions ([757ff80](https://github.com/narnaud/git-loom/commit/757ff809afc4e02f47be7c30625dcea679ec07af))
* **push:** show 'Pushed' success message before PR operations ([4d10e8a](https://github.com/narnaud/git-loom/commit/4d10e8adc8b1a170d4b71076022fbaf156f6ca19))
* **push:** skip PR creation when pushing upstream target branch ([d388c6e](https://github.com/narnaud/git-loom/commit/d388c6eb5c09209c13f4d9f97462f8702a3216c9))
* **push:** use bare branch name for existing PR detection ([810c18b](https://github.com/narnaud/git-loom/commit/810c18b92183ddf25584557b7a5dcd112292dc3d))
* **push:** use commondir for Gerrit hook detection in worktrees ([82fb865](https://github.com/narnaud/git-loom/commit/82fb8652f2525fd8fb68eb3637d7acc48ffa3c01))
* **push:** use msg::warn for CLI install advisory messages ([72db4c1](https://github.com/narnaud/git-loom/commit/72db4c1956296a8fc2a11802afe292e51f7067df))
* **push:** warn on unrecognized loom.remote-type config value ([112b36f](https://github.com/narnaud/git-loom/commit/112b36f1674bf4314a0e8f4e014f811c4f5f2d8b))
* **push:** warn when gh pr create fails instead of silent success ([00e50b3](https://github.com/narnaud/git-loom/commit/00e50b3b98080221b90fef3a15a701e899bbd434))
* **trace:** use repo.path() for log directory, fixing linked worktrees ([acf0171](https://github.com/narnaud/git-loom/commit/acf017180e3bcf2aeddab481b55fc086e0f4dd61))
* **unmerge:** replace dead .with_context() with .expect() ([ebdcc9e](https://github.com/narnaud/git-loom/commit/ebdcc9e84d84655176728f3a43a94e0f3ceda6a2))
* **update:** use safe delete for gone-upstream branch cleanup ([54e1c2f](https://github.com/narnaud/git-loom/commit/54e1c2f942cf762354f3dc8e369157546ecf66c9))
* **weave:** make move_commit and fixup_commit return Result, validate before removing ([650a69c](https://github.com/narnaud/git-loom/commit/650a69cfbe0eb55c578528c20570d5970ab5ff1f))
* **weave:** preserve co-located update_refs when dropping stacked branch ([882a901](https://github.com/narnaud/git-loom/commit/882a901c369e844a3670388baf6ae54a451245d6))
* **weave:** transfer update_refs when dropping commits ([ba115d6](https://github.com/narnaud/git-loom/commit/ba115d6a2ed5825fc835d1b1c72051f025fd3c36))


### Documentation

* add a favicon to the documentation ([9112225](https://github.com/narnaud/git-loom/commit/911222531496bc0ad5eac0d10ed380de0f33a41b))
* add git-loom banner ([e585a00](https://github.com/narnaud/git-loom/commit/e585a00698e992da00333bdc82174802dd3284a7))
* **branch:** clarify hideBranchPattern uses prefix matching, not glob ([03770fb](https://github.com/narnaud/git-loom/commit/03770fbd3720fc62bf8239a41a1f6866cd6bf714))
* change tagline for a more specific one ([e50c2f6](https://github.com/narnaud/git-loom/commit/e50c2f62af060178e5ab306dd9068d98ee7793ac))
* restructure and add colors for the help ([c05acc6](https://github.com/narnaud/git-loom/commit/c05acc649d46ad82cbdf8f1c68873912d69b8543))
* rewrote branch documentation to handle branch subcommands ([606b431](https://github.com/narnaud/git-loom/commit/606b431513f3ad6292b1231f74927c0d143484c8))
* **update:** document intentional auto-abort on rebase conflict ([022002d](https://github.com/narnaud/git-loom/commit/022002d575bf1fd6b67c22166e2faecd580d90f1))
* use a screenshot instead of a screencast (annoying) ([e66b626](https://github.com/narnaud/git-loom/commit/e66b626b00bad12e06fb77b89fda3f2f59940a1a))


### Tests

* **branch:** add merge + unmerge round-trip test ([71ef336](https://github.com/narnaud/git-loom/commit/71ef336ab6388d3b91073a4e0c8afabb87706849))
* **push:** add unit tests for extract_gh_repo URL parsing ([d64ca79](https://github.com/narnaud/git-loom/commit/d64ca796c0374661d4e4de145cf8003cf5325252))
* **weave:** add unit tests for weave_branch ([bf9f549](https://github.com/narnaud/git-loom/commit/bf9f54998ba45ee21026ab5dea80d0c52d256b3d))


### Other

* adapt image for github and mdbook ([482ed48](https://github.com/narnaud/git-loom/commit/482ed482c46ae1442d94ce4b4f6cd0d28615c045))
* **deps:** bump tempfile from 3.26.0 to 3.27.0 ([282036f](https://github.com/narnaud/git-loom/commit/282036f40ac9c02fb4e4bbdef83c4e1ffc76206e))
* simplify README, link to documentation ([f74fd32](https://github.com/narnaud/git-loom/commit/f74fd32d06bab6ce99b6d120b8e25207d8ffd520))
* update completions scripts ([17f2fc4](https://github.com/narnaud/git-loom/commit/17f2fc4c18689ee22db8ad53ebf42048933e4ea4))

## [0.14.0](https://github.com/narnaud/git-loom/compare/v0.13.0...v0.14.0) (2026-03-10)


### Features ✨

* add common aliases to some commands ([1c06ca8](https://github.com/narnaud/git-loom/commit/1c06ca800995380ccb304083ab2500c3660f45e4))
* **push:** Allow ssh host aliases and non-standard remote names ([cc620e7](https://github.com/narnaud/git-loom/commit/cc620e7c2861576ef386d7f9d34c3a9596706eca))
* **push:** auto-generate PR title and description from branch commits ([b5d5030](https://github.com/narnaud/git-loom/commit/b5d5030448684ce15a7c54e35f3be5eaa9a7d628))
* **push:** display Gerrit review URLs after push ([347e337](https://github.com/narnaud/git-loom/commit/347e33736c7ecb285b63cf67c825da3c4ffb4a34)), closes [#69](https://github.com/narnaud/git-loom/issues/69)
* **status:** show conflicted files with !! marker in bold red ([3a9a31d](https://github.com/narnaud/git-loom/commit/3a9a31d3adb36739dfabf8502124cae97d5a3baa)), closes [#67](https://github.com/narnaud/git-loom/issues/67)


### Bug Fixes 🐞

* **push:** fix Azure PR description and JSON output ([291b6d6](https://github.com/narnaud/git-loom/commit/291b6d69107ef6dd4ad712a66d95a3cf959601de))
* **push:** fix calling `az` on Windows ([b9cc2c7](https://github.com/narnaud/git-loom/commit/b9cc2c735a28f61e042f555049866a5e2ba38a9d))
* **push:** use serde_json to parse Azure and GitHub CLI output ([1a71d4c](https://github.com/narnaud/git-loom/commit/1a71d4cb4cc953f8350db77e35a274c38c74827d))


### Documentation

* **push:** document auto-generated PR title and description ([42dc767](https://github.com/narnaud/git-loom/commit/42dc76765832d3955dd6a71d91d7f83a4c03b155))
* **push:** document Gerrit review URL display after push ([269c54e](https://github.com/narnaud/git-loom/commit/269c54e92cab6e3249417fcc4f346beff6ecf964))
* **status:** document conflict display with !! marker ([8280ddd](https://github.com/narnaud/git-loom/commit/8280ddda7f470c0618f1c9ba33962ab12a6df40b))
* update help to be more complete ([00e61c3](https://github.com/narnaud/git-loom/commit/00e61c33302bb8287461cf751aabfa5c50e73187))


### Changes

* update warn message and use it for branch deletion ([9ea9ffc](https://github.com/narnaud/git-loom/commit/9ea9ffcc2f67ada5946231d740c3c23df25b1e78))

## [0.13.0](https://github.com/narnaud/git-loom/compare/v0.12.0...v0.13.0) (2026-03-08)


### Features ✨

* add `show` command for viewing commits by short ID ([#36](https://github.com/narnaud/git-loom/issues/36)) ([fdf954a](https://github.com/narnaud/git-loom/commit/fdf954a7883050a208d57284b8adcba009f62085))
* **branch,reword:** warn when branch name matches hidden pattern ([54e0b2c](https://github.com/narnaud/git-loom/commit/54e0b2c1ae8dfa28b7b4b05912f6449d1334ddab))
* **drop:** support dropping files and all local changes ([5c2727d](https://github.com/narnaud/git-loom/commit/5c2727d45efa523bbe58a86a9becfd25d516b576)), closes [#50](https://github.com/narnaud/git-loom/issues/50)
* **fold:** add --create flag to create and move commits into new branches ([ba6ef5a](https://github.com/narnaud/git-loom/commit/ba6ef5ab1a328c2550ffa4f81209a83533a60a7a)), closes [#37](https://github.com/narnaud/git-loom/issues/37)
* **push:** Add a --no-pr flag to push directly ([d53e726](https://github.com/narnaud/git-loom/commit/d53e726f0fac86f37ba8fea7f1b990ee0b1fedca))
* **push:** add AzureDevOps remote type with az CLI integration ([71dc11d](https://github.com/narnaud/git-loom/commit/71dc11d79f8f989abde1ffa9d81e2e5947017731))
* show new commit hash after rewrite operations ([23904c5](https://github.com/narnaud/git-loom/commit/23904c5d738c9c43965b8cd66c7b852bac71aa63)), closes [#19](https://github.com/narnaud/git-loom/issues/19) [#40](https://github.com/narnaud/git-loom/issues/40)
* **status:** add remote info on the branch name ([1ab7d26](https://github.com/narnaud/git-loom/commit/1ab7d26529c4dd6983f200a17cba4521456df63d))
* **status:** Allow -f to filter files to specific commits ([84e715c](https://github.com/narnaud/git-loom/commit/84e715c7d70dae9bc43e1bfbd0a3ed3eb68de681)), closes [#45](https://github.com/narnaud/git-loom/issues/45)
* **status:** group tracked changes before untracked files ([b95e117](https://github.com/narnaud/git-loom/commit/b95e117dc090d889ee111cf0601c17d7d45574cf))
* **status:** hide local-* branches by default with --all flag ([8664598](https://github.com/narnaud/git-loom/commit/866459890cf856f08832b39fd2b1080f30a18700)), closes [#38](https://github.com/narnaud/git-loom/issues/38)
* **status:** multi-column layout for untracked files ([0ebc6fa](https://github.com/narnaud/git-loom/commit/0ebc6faafd4a4829b78fcf29e4e685936add9d07)), closes [#41](https://github.com/narnaud/git-loom/issues/41)
* **theme:** add --theme flag with light/dark/auto support ([edb251c](https://github.com/narnaud/git-loom/commit/edb251c041188c3205635d8c426540cd19e54ac0))
* **update:** Remove local branches with gone upstream after update ([2634724](https://github.com/narnaud/git-loom/commit/263472401af983b5a2e8b0c9bbdb0c33b5d9a9ea)), closes [#56](https://github.com/narnaud/git-loom/issues/56)


### Bug Fixes 🐞

* eliminate TOCTOU race in stage_path ([a9fc62e](https://github.com/narnaud/git-loom/commit/a9fc62e108b385c10d8979331567c400e4500e90))
* **push:** detect existing PR and display URL instead of opening browser ([554e7df](https://github.com/narnaud/git-loom/commit/554e7dfb869f9b92b24b0ed677fd8b1dfb379226))
* **reword:** show reworded commit hash instead of merge commit hash ([c435705](https://github.com/narnaud/git-loom/commit/c4357058fd3ac55236549cf9f0764300c7ca66dd)), closes [#35](https://github.com/narnaud/git-loom/issues/35)
* **shortid:** enforce 2-char minimum and commit-first allocation ([5fb0062](https://github.com/narnaud/git-loom/commit/5fb0062e5e8d22f75944381091086411e2305ea6))
* **status:** New file should appear with red ?? ([0fbbdc5](https://github.com/narnaud/git-loom/commit/0fbbdc5ec99f20c5784e0ef18da808f1ca3be50b))


### Documentation

* add show command to README, CLAUDE.md, and docs site ([af6c417](https://github.com/narnaud/git-loom/commit/af6c417b91f16aa2ef900a5afd8bbf4025d8d3bd))
* Add tutorial and recipe guides ([9c9ded2](https://github.com/narnaud/git-loom/commit/9c9ded2c6372b37d6ade9486944aa3d6edebce62))
* **drop:** document file drop and zz drop-all behavior ([0ede693](https://github.com/narnaud/git-loom/commit/0ede69358d5ce9ff6fe601b6b947b9dda4ff5410))
* fix code to avoid scrollbar ([2d4f5cd](https://github.com/narnaud/git-loom/commit/2d4f5cde6f3446d201d75826c018070fc5d05141))
* **fold:** document --create flag ([b582ffe](https://github.com/narnaud/git-loom/commit/b582ffe91887178f37a927b923dc33e8489e20fa))
* **push:** document Azure DevOps support in README and user docs ([d0573ef](https://github.com/narnaud/git-loom/commit/d0573ef05f4ec7d32f231dc9f630729b169e003c))
* **push:** update push documentation for PR detection behavior ([43a850e](https://github.com/narnaud/git-loom/commit/43a850e922b15f98b379658bf99874fc34e933b6))
* **push:** Update with the --no-pr flag ([e8fa812](https://github.com/narnaud/git-loom/commit/e8fa81296b43d68b4ab39a5fb74b5f71bf9f9ab2))
* reorder configuration settings ([377bff1](https://github.com/narnaud/git-loom/commit/377bff11cf08610db49db184e9ab65ab5b118193))
* **status,branch,reword:** document hidden branches feature ([240548f](https://github.com/narnaud/git-loom/commit/240548f7effadeeb751b0ebffd3f0ff5daebf03f))
* **status:** Document -f commit filter option ([44b52aa](https://github.com/narnaud/git-loom/commit/44b52aa2bababdb62d356e7aada94849cad2f4ba))
* **status:** Update the documentation with latest changes ([0c04d6c](https://github.com/narnaud/git-loom/commit/0c04d6c966b75046738b56ccfa370ff6c8fcd295))
* **theme:** document --theme flag in README and docs ([b98a90a](https://github.com/narnaud/git-loom/commit/b98a90a31cdcc6ac99d56b5a8d869e5ad27d940d))
* update status to add remote indicators ([2e1fe6a](https://github.com/narnaud/git-loom/commit/2e1fe6acd6c986c5a0586426109182d47688f4e9))
* update usage instructions for the no command case ([5e9a3e9](https://github.com/narnaud/git-loom/commit/5e9a3e963bf2bcd21d7a69388368b2486b2f889e))
* **update:** Document --yes flag and gone upstream cleanup ([4ad9e73](https://github.com/narnaud/git-loom/commit/4ad9e73fc7dd878bd2e1be6de31c437a1e8f9ddc))


### Changes

* extract shared run_git_captured helper ([69dd5c4](https://github.com/narnaud/git-loom/commit/69dd5c4d6577d15f4d7b55c9b594f803a56ae408))
* reuse run_git_interactive in git_commit ([9f9532b](https://github.com/narnaud/git-loom/commit/9f9532bbdde78c56fc9d9e8d457c1e91e289fc23))
* **show:** pass branch name directly to git show ([5dbdbfb](https://github.com/narnaud/git-loom/commit/5dbdbfbc5f38339d1d881f6ac6e1fa1f81aea531))
* **status:** use dedicated theme colors for remote indicators ([3367af4](https://github.com/narnaud/git-loom/commit/3367af4ded14ec18fef52ac0f793532b373dd17c))
* **tests:** extract common git ops into TestRepo helpers ([65af6cd](https://github.com/narnaud/git-loom/commit/65af6cd56d050d38748d1ad3e1f817166db53064))


### Other

* add show command to completion scripts ([cd7f32a](https://github.com/narnaud/git-loom/commit/cd7f32a88e821240759e88cda40836de6dd309d3))
* **claude:** Update permissions ([1c84efe](https://github.com/narnaud/git-loom/commit/1c84efea3314e048948fd65fa35bbc2f6f479bd5))

## [0.12.0](https://github.com/narnaud/git-loom/compare/v0.11.0...v0.12.0) (2026-03-06)


### Features ✨

* **commit:** allow loose commits even when local commits exist ([c5ee426](https://github.com/narnaud/git-loom/commit/c5ee426f99da22016169c6b8d74aa411283477ae))
* support `fold zz <commit>` to fold all working tree changes ([f0b76ba](https://github.com/narnaud/git-loom/commit/f0b76ba25a1a004139a82f81f55e265184bfa4dd))
* **trace:** add per-invocation command audit trail ([667b13e](https://github.com/narnaud/git-loom/commit/667b13eb5bace89905592e5971b638f788f84f3f))


### Bug Fixes 🐞

* **branch:** Fix creation of branch on a commit which resolves to HEAD ([6c7e8d9](https://github.com/narnaud/git-loom/commit/6c7e8d933a3cdcc59ccfae00456dabd3d55bb506))
* detect upstream remote for GitHub PR target repo ([6a0f19e](https://github.com/narnaud/git-loom/commit/6a0f19eb76ce10cde5d373440e42cb9b5bc8b704))
* don't recurse into untracked dirs (too noisy) ([bdb3cf5](https://github.com/narnaud/git-loom/commit/bdb3cf5ced97a17d3cd51bae2d88af71d376ec87))
* fold commit to branch without section in Weave graph ([b043cb2](https://github.com/narnaud/git-loom/commit/b043cb2c08e1483c64f4b69dd275cdad6fa30e7e))
* hide upstream's local counterpart from status when at merge-base ([0715f7d](https://github.com/narnaud/git-loom/commit/0715f7ddd2b5813d4ccf440933a9877dfb13785b))
* not giving a new name for a branch in git reword is a noop ([be3ae12](https://github.com/narnaud/git-loom/commit/be3ae120aa2ab199c61f8dfdb179b6127cae0d20))
* only create loose commits when branch name matches upstream ([942cf85](https://github.com/narnaud/git-loom/commit/942cf8599c996ec671a365b2b2696b6039ab29e7))
* **push:** Fix re-pushing a branch to github ([408e4c2](https://github.com/narnaud/git-loom/commit/408e4c20eecc4f86bd86ddc3188c3b7073d4f1ef))
* **trace:** Don't show '\' on Linux. Show '/' on Windows instead ;) ([2bb0a26](https://github.com/narnaud/git-loom/commit/2bb0a2697edba90676989cdba912a87b77d3126e))
* **weave:** add # comment marker before commit messages in todo ([7f9c8e1](https://github.com/narnaud/git-loom/commit/7f9c8e1160668c9a23e0c37b58466c5df2317012))


### Performance Improvements ⚡

* skip file gathering in resolve_shortid when not needed ([028c1f5](https://github.com/narnaud/git-loom/commit/028c1f5e90a1815b4d689cde625c5d5057fc61f3))


### Documentation

* add trace command documentation ([48cb8f3](https://github.com/narnaud/git-loom/commit/48cb8f310b384a1bd5ac08d9919a33b490640dfe))
* Fix pre-commit command in README ([c874c5f](https://github.com/narnaud/git-loom/commit/c874c5f4d401a986d331ec76b2a811adedec118a))
* reorder commands in documentation ([0bfaa7b](https://github.com/narnaud/git-loom/commit/0bfaa7bb138db1ad64d180021f361081af3bc3cc))
* update all specifications and documentation based on last changes ([74b154e](https://github.com/narnaud/git-loom/commit/74b154e5f5c3af2d416451d68ea931a7a65855ae))


### Changes

* add Target::expect_branch() and use it in push and commit ([4b7fdc8](https://github.com/narnaud/git-loom/commit/4b7fdc8b53dcd54d2a5b28b96873ae3e05c47674))
* avoid double path construction in detect_remote_type ([41518ee](https://github.com/narnaud/git-loom/commit/41518ee3f60bd105e89081ef699e39f4cfce75d9))
* compute find_owned_commits once in drop_branch_with_info ([403e4a8](https://github.com/narnaud/git-loom/commit/403e4a8cb1575b0a7196f2df17c1229cc918c8f7))
* extract pending_refs helpers in weave::to_todo ([090533f](https://github.com/narnaud/git-loom/commit/090533fae6c4a47a2529bb0e46eed491c367c061))
* remove duplicate do_split_at_pause in split.rs ([d675669](https://github.com/narnaud/git-loom/commit/d6756699ce493135ca081c4c2f79ce0138434be0))
* reuse git::upstream_local_branch in extract_target_branch ([112a21b](https://github.com/narnaud/git-loom/commit/112a21bc4022d7e96c87665cdb0becb1e2d8c91f))
* Update the help to organize commands ([66147ec](https://github.com/narnaud/git-loom/commit/66147ecdddb27f219000904f19e85f706005339c))
* use e.to_string() instead of format!("{}", e) ([777ce87](https://github.com/narnaud/git-loom/commit/777ce871ef2cfa90ea4fcbd630e5d7dc0dbd6a6c))


### Tests

* Fix tests on Linux ([08ae7f7](https://github.com/narnaud/git-loom/commit/08ae7f79621f4bf653f414ff713a877c17887b35))


### Other

* Add split command to shell completions ([a0bcbcf](https://github.com/narnaud/git-loom/commit/a0bcbcf46435e5a5035c0bd45ab9c3255d24a357))
* **deps:** bump actions/checkout from 4 to 6 ([0990c22](https://github.com/narnaud/git-loom/commit/0990c22d2d1979abe37ff6816d7326e8234ee597))
* **deps:** bump actions/upload-pages-artifact from 3 to 4 ([c5db278](https://github.com/narnaud/git-loom/commit/c5db278f9b6e630e00fc138299db6e7e2045f940))
* **deps:** bump chrono from 0.4.43 to 0.4.44 ([124b448](https://github.com/narnaud/git-loom/commit/124b448d14b377f84e84a86a681b23626e58806d))
* **deps:** bump clap from 4.5.57 to 4.5.60 ([3a7ced9](https://github.com/narnaud/git-loom/commit/3a7ced9061a74504083264ca10bd1594819d6bca))
* **deps:** bump tempfile from 3.24.0 to 3.26.0 ([dbfc4a4](https://github.com/narnaud/git-loom/commit/dbfc4a48e3eff6c9336d2f681e203300d1f071fe))
* **deps:** Update all dependencies ([0156d99](https://github.com/narnaud/git-loom/commit/0156d99f9ae20d48f40e1d5ed7f01b564c07282e))
* fix clippy error (if-let chain) ([f7f0baa](https://github.com/narnaud/git-loom/commit/f7f0baa408e81537cc2e594baebc71ae11a9a3e3))

## [0.11.0](https://github.com/narnaud/git-loom/compare/v0.10.0...v0.11.0) (2026-03-01)


### Features ✨

* Add context commits before base in `loom status` ([aa9bb99](https://github.com/narnaud/git-loom/commit/aa9bb997d275f5099233ff681321cb59365f91da))
* Add split command to split a commit into two ([98b8ce6](https://github.com/narnaud/git-loom/commit/98b8ce6a99bea752ff291ea3bcea7105392e67e3))
* Auto-create loose commit when integration branch matches remote ([8274135](https://github.com/narnaud/git-loom/commit/82741353ae0a75e284c98d35d5837ca37378de27))
* Drop on a file restores it with confirmation ([a07697d](https://github.com/narnaud/git-loom/commit/a07697d4b6bdcbaaef7d8247ff08898ef6164bd7))


### Bug Fixes 🐞

* Preserve woven merge topology during update rebase ([5af65cf](https://github.com/narnaud/git-loom/commit/5af65cfadec7894d805e84b8e13beda9eeb49b18))
* Skip PR creation when pushing the upstream branch on GitHub ([0a11b3c](https://github.com/narnaud/git-loom/commit/0a11b3cb8c94090c24559b12dac63ed6947b23bb))
* Use git editor instead of inquire prompt for split commit message ([3d0dc19](https://github.com/narnaud/git-loom/commit/3d0dc198f4f5e437611cf9cd3eee2be0300be8d1))


### Documentation

* Add absorb command and missing drop --yes flag ([4b5f0e7](https://github.com/narnaud/git-loom/commit/4b5f0e7af4fa329837e715439972b40fdcf44e54))
* Add context commits to status spec and documentation ([d76301d](https://github.com/narnaud/git-loom/commit/d76301d36043234ec8d1f6ec8bca2114a3a315cb))
* Add split command and loose commit documentation ([484ff6b](https://github.com/narnaud/git-loom/commit/484ff6b1e525b33c622f0c5b94d0a6c9e0a3a2a6))
* Update drop specs and docs ([5546494](https://github.com/narnaud/git-loom/commit/55464940aaf97d383defe3d88e4501877fe3916c))


### Other

* Add CODEOWNERS ([148978f](https://github.com/narnaud/git-loom/commit/148978f88ff8730288be5f2f3e0bf94c833b453e))
* Add release profile for optimized binary size ([d6c10af](https://github.com/narnaud/git-loom/commit/d6c10af7f85cc2accd1b29d93b765edb92b17422))
* Fix pre-commit codespell skip file ([7fbf725](https://github.com/narnaud/git-loom/commit/7fbf725be4a166ae00395cb6d4dd2cd3d94bc662))
* Fix spelling ([e25a2d7](https://github.com/narnaud/git-loom/commit/e25a2d745aee7e4fce4854a1bdc5bfccbd8abe10))
* Update pre-commit hooos ([0afe346](https://github.com/narnaud/git-loom/commit/0afe3467d42145d139879f87d763cde6add9da0e))

## [0.10.0](https://github.com/narnaud/git-loom/compare/v0.9.1...v0.10.0) (2026-02-28)


### Features ✨

* Add absorb command to auto-distribute changes into originating commits ([ec44642](https://github.com/narnaud/git-loom/commit/ec44642f5638f8bd695f757b3b959d7f88c2bb06))


### Bug Fixes 🐞

* **ci:** Vendor OpenSSL for aarch64-linux cross-compilation ([39624d4](https://github.com/narnaud/git-loom/commit/39624d41aa78b561bb0fd07fc22ed4d0a4015aae))


### Performance Improvements ⚡

* Avoid multiple calls to gather_repo_info ([4a86dfb](https://github.com/narnaud/git-loom/commit/4a86dfbe31c5cd5c6881a8c64135590d434ff468))


### Documentation

* Add screencast to README and documentation introduction ([a2c9806](https://github.com/narnaud/git-loom/commit/a2c9806cd2884ae1e8e4abe82a7074bcf977715c))


### Other

* **ci:** Remove x86_64 macOS target and suppress brew warning ([d9c85e8](https://github.com/narnaud/git-loom/commit/d9c85e89901cd91daf88fd29c5273942c5f8fea3))
* Update shell completions for absorb, drop --yes, and status --files ([2165feb](https://github.com/narnaud/git-loom/commit/2165feb0aac21aca740df4b6569cdfd0d491bf85))

## [0.9.1](https://github.com/narnaud/git-loom/compare/v0.9.0...v0.9.1) (2026-02-27)


### Bug Fixes 🐞

* Add missing version flag ([2bc087c](https://github.com/narnaud/git-loom/commit/2bc087c48d9846ffbd576edb8b8967c8c7f52d8b))
* **ci:** Fix build on Linux and Mac ([7483944](https://github.com/narnaud/git-loom/commit/7483944d20b57e67e8e61c8ec1ad5138401ce77b))
* **cli:** Add --files bare option, to match status ([5eba86a](https://github.com/narnaud/git-loom/commit/5eba86a6f6167b34e6dfa98e3cdbc851cdf213a3))
* **commit:** Preserve working-tree changes on rebase conflict rollback ([db02745](https://github.com/narnaud/git-loom/commit/db027456a5c1ec301e1c94b36a155d31fd7ee49c))
* **drop:** Add confirmation prompt and preserve inner branches when dropping stacked branches ([1a08451](https://github.com/narnaud/git-loom/commit/1a0845102cca567cb6793b875c58f59a7399cd7f))
* Fail early in bare repository ([b110efd](https://github.com/narnaud/git-loom/commit/b110efdec3f46c0759a5bfc03492a5acd248a1ab))
* **fold:** Prevent autostash conflicts when folding files into woven branch commits ([818ac4a](https://github.com/narnaud/git-loom/commit/818ac4af0e3d8e30acd655ead8c2ac1a24ebc618))
* Strip misleading hint lines from aborted rebase errors ([0e44089](https://github.com/narnaud/git-loom/commit/0e4408906d54610b5b4831fed08960a830a5ada0))
* **update:** Show clean error on rebase conflict instead of raw git hints ([c0e0fb4](https://github.com/narnaud/git-loom/commit/c0e0fb4aa53f2679bb294a06e7dedb4d8005b091))
* **weave:** Update merge commit message when commit moves between branches ([56042c8](https://github.com/narnaud/git-loom/commit/56042c8422e92c7bab15bb8346b7af7b7f80168c))


### Other

* **ci:** Add dependabot ([2a49ec1](https://github.com/narnaud/git-loom/commit/2a49ec192c1d6eef5d2a8ba7f8f4a4ccee28991d))
* Update inquire ([7fcb9cc](https://github.com/narnaud/git-loom/commit/7fcb9ccf278a668bed703dc65ac0660f46c5c1bd))

## [0.9.0](https://github.com/narnaud/git-loom/compare/v0.8.0...v0.9.0) (2026-02-26)


### Features ✨

* **ci:** Publish to crates.io and package on Linux and Mac ([8cbe96e](https://github.com/narnaud/git-loom/commit/8cbe96ece2db6b07135535a6c9f99eb7bdc02586))
* **update:** Show latest upstream commit after successful update ([a607fd1](https://github.com/narnaud/git-loom/commit/a607fd1de23ad9098ecd17bab1158809a49ef592))


### Documentation

* Update installation steps ([f4a1fe9](https://github.com/narnaud/git-loom/commit/f4a1fe94f537a204ef6f5df27ed5fb13a0bd3d3b))


### Other

* Add crates.io package metadata ([938a2bc](https://github.com/narnaud/git-loom/commit/938a2bcd1625c1e3b7c5531e2998af0b70f9f81a))

## [0.8.0](https://github.com/narnaud/git-loom/compare/v0.7.0...v0.8.0) (2026-02-26)


### Features ✨

* Add colored success/error messages ([ab37051](https://github.com/narnaud/git-loom/commit/ab37051f467c2cb0cdba00b70124159317b276bc))
* Highlight command-line values in msg output ([73dbe8d](https://github.com/narnaud/git-loom/commit/73dbe8d2fb62a89c8a946fb2bb404e8331720cab))
* Show hint lines with blue arrow on multi-line errors ([8233634](https://github.com/narnaud/git-loom/commit/82336348ca2e93e8cb8d5c5eb29921b5832f160b))
* Support GitHub fork workflow in init and push ([ae9c702](https://github.com/narnaud/git-loom/commit/ae9c702a784ad2ce714a5465fa41590bd41c0251))


### Documentation

* Add mdBook documentation site with GitHub Pages deployment ([c813357](https://github.com/narnaud/git-loom/commit/c813357840db8008613316548ddef4a796d3e564))


### Changes

* Replace cliclack spinner with custom spinner in msg module ([e2aefea](https://github.com/narnaud/git-loom/commit/e2aefeadf57a56b16dee75be5d21664ec40d12d5))
* Replace cliclack with inquire, add prompt helpers in msg module ([3889b21](https://github.com/narnaud/git-loom/commit/3889b211765682a78b5062c2062f45f49e24c833))


### Other

* **claude:** Update permissions ([b95bdd1](https://github.com/narnaud/git-loom/commit/b95bdd190ce58997faad8e2fa9edeec0f1cf4343))

## [0.7.0](https://github.com/narnaud/git-loom/compare/v0.6.0...v0.7.0) (2026-02-23)


### Features ✨

* Add `-f` flag to `git loom status` to show per-commit files ([e4d8a85](https://github.com/narnaud/git-loom/commit/e4d8a8532c4fe393f35d3e1a44b787c68dd1f6df))
* Add CommitFile fold operations to move/uncommit individual files ([8905bf3](https://github.com/narnaud/git-loom/commit/8905bf3dbdd2ff81e81bb1ccc726dd9fce225879))


### Bug Fixes 🐞

* Add rollback and error recovery to rebase-based operations ([bdbf530](https://github.com/narnaud/git-loom/commit/bdbf53049aeb2580e63c1070e9fa25091f1f46a3))


### Changes

* Change default init branch name from "loom" to "integration" ([deba54d](https://github.com/narnaud/git-loom/commit/deba54d5cd4b8c1c8cbea8998bed372826b6d93a))


### Other

* **claude:** Allow cd ([6717b66](https://github.com/narnaud/git-loom/commit/6717b666ac7b888c9d3b492fe99ee8a0dd17c7c7))

## [0.6.0](https://github.com/narnaud/git-loom/compare/v0.5.1...v0.6.0) (2026-02-22)


### Features ✨

* Add `git loom push` to push feature branches to remote ([5a3af25](https://github.com/narnaud/git-loom/commit/5a3af25ab5fe9aec058a542bb3b86523ba77b60e))
* Add uncommit via `git loom fold <commit> zz` ([31fe70a](https://github.com/narnaud/git-loom/commit/31fe70a3c7393ee9e53670e8718bca072052e971))


### Documentation

* Add Configuration section to README ([6e323dc](https://github.com/narnaud/git-loom/commit/6e323dc0c0f4b04b7a9ec2d3b02f75663a425545))


### Changes

* Migrate error handling from Box&lt;dyn Error&gt; to anyhow ([7ccf6c6](https://github.com/narnaud/git-loom/commit/7ccf6c63f0bf40360d68905801fbe14ccfcb2b99))

## [0.5.1](https://github.com/narnaud/git-loom/compare/v0.5.0...v0.5.1) (2026-02-21)


### Bug Fixes 🐞

* Remove completions from completions matcher ([c11909b](https://github.com/narnaud/git-loom/commit/c11909b9693ecc4ef52268395e64c139e931c3f2))

## [0.5.0](https://github.com/narnaud/git-loom/compare/v0.4.1...v0.5.0) (2026-02-21)


### Features ✨

* Add completions for clink and powershell ([8c96ed1](https://github.com/narnaud/git-loom/commit/8c96ed17a95b2b8a6ff00e50e00cf2b96d33088a))


### Documentation

* Remove architecture details from the specifications ([75ba39f](https://github.com/narnaud/git-loom/commit/75ba39f33ccc9f3123d6ece4fde2397efbc9192d))
* Update README.md file ([bc4664c](https://github.com/narnaud/git-loom/commit/bc4664c385e5f3ce3f0eef81e9d47d05eeea5898))


### Other

* Add lua script for clink completions ([27f4ca3](https://github.com/narnaud/git-loom/commit/27f4ca33f333cfb9ad85d7d16895131ef6c6a59e))

## [0.4.1](https://github.com/narnaud/git-loom/compare/v0.4.0...v0.4.1) (2026-02-20)


### Documentation

* Update specs following Weave graph model refactor ([35f47c9](https://github.com/narnaud/git-loom/commit/35f47c9132c0ac9d5286348c469c2d001b4da7ed))


### Changes

* Unified interactive rebase via Weave graph model ([9f2ba3d](https://github.com/narnaud/git-loom/commit/9f2ba3d38342cb9ddc124cb8e602d27b40f1021e))


### Other

* **claude:** Update following weave refactoring ([ead99d7](https://github.com/narnaud/git-loom/commit/ead99d7856cfbca74fe22a9c8fa966ae42dfda3e))

## [0.4.0](https://github.com/narnaud/git-loom/compare/v0.3.0...v0.4.0) (2026-02-19)


### Features ✨

* Add minimum git version check ([f00e75c](https://github.com/narnaud/git-loom/commit/f00e75c85f51c6a8699946f8eae31b79c32f9cc7))
* Allow dirty working tree for some commands ([6b01029](https://github.com/narnaud/git-loom/commit/6b01029ae28dee8aef4e018140b12b603cd9b856))
* **branch:** "Weave" branch if needed ([f215b12](https://github.com/narnaud/git-loom/commit/f215b12a1c7efb94289b8ac5876780142005e889))
* **branch:** Create a new branch with the `branch` command ([11be764](https://github.com/narnaud/git-loom/commit/11be7645afa23b686949ec897f1ae09f62674c35))
* **commit:** Add the commit command ([79b1358](https://github.com/narnaud/git-loom/commit/79b135852dae77a555ff8f6d7b358f079716a88d))
* **drop:** Add the drop command ([ae3d8e9](https://github.com/narnaud/git-loom/commit/ae3d8e9d938b0d8b8f8a6f08c6685ed0fcc2a86e))
* **fold:** Add fold command ([bed1219](https://github.com/narnaud/git-loom/commit/bed1219ea6b0d72b4428eef33b58b786fc54cc91))
* **init:** Add init command ([b37466a](https://github.com/narnaud/git-loom/commit/b37466a85a8aab12a0387e1199b5da8cce4701a9))
* **status:** Use different characters for staged/unstaged status ([c5107e6](https://github.com/narnaud/git-loom/commit/c5107e6c337df4ab241d77614ee0417c8fc4f4dc))
* **update:** Add update command ([892322e](https://github.com/narnaud/git-loom/commit/892322e28c90e91d0c99af9a37805ba55d7cb07c))


### Bug Fixes 🐞

* **commit:** Create parallel branches if the branch has no commits ([fcd8e8f](https://github.com/narnaud/git-loom/commit/fcd8e8ff2ab05e5e1948de9939385b2bb13f4c0e))
* Fix clippy warning, remove unused method ([e3f3aae](https://github.com/narnaud/git-loom/commit/e3f3aae46fecc1b30c2af81644083e38693b7ce3))
* Fix dropping co-located branches ([d424ef9](https://github.com/narnaud/git-loom/commit/d424ef921a13a585c9867ac0f73472b3ea7babd8))
* Moving a commit during the interactive rebase ([e7eff18](https://github.com/narnaud/git-loom/commit/e7eff186e0928d7f59d31678804488a6d2e7802d))


### Documentation

* Add commit command ([2a1c649](https://github.com/narnaud/git-loom/commit/2a1c64981f8e4a92c3a3f398e62cdcc7d2a0750a))
* Add fold command ([ba1226f](https://github.com/narnaud/git-loom/commit/ba1226fbc27c3350b0d77a528a0cf34bb195055b))
* Add init command ([c1814e3](https://github.com/narnaud/git-loom/commit/c1814e33fd933886645dea3affc8cb69c293a95e))
* Add the drop command ([c13bca2](https://github.com/narnaud/git-loom/commit/c13bca27541243cb83a96e084e67492040631aa6))
* Add update command ([f751439](https://github.com/narnaud/git-loom/commit/f7514390242f19b0c285470ec6625409c0f9b363))
* **branch:** Add branch command specification ([cf93149](https://github.com/narnaud/git-loom/commit/cf931491d74ea662e4d11811a213c58e0b444e6b))
* Update documentation to match code ([8a89878](https://github.com/narnaud/git-loom/commit/8a898785ade47bbb1bba0b8b77692036ba5bfe3d))
* Update specs following latest changes ([6356138](https://github.com/narnaud/git-loom/commit/6356138cefac2fd2aa46e0ca996e30d2ad6a31d9))
* Update the rebase editor spec ([ff68624](https://github.com/narnaud/git-loom/commit/ff68624f49d2b2775eefa45c48da320819a5d668))


### Changes

* Add utility methods for pre-condition, add consistent error messages ([b56af32](https://github.com/narnaud/git-loom/commit/b56af323e6ce17f61d468ddcfdf0e5dd999beb80))
* Improve code quality and error handling ([bde5218](https://github.com/narnaud/git-loom/commit/bde5218099a41a75f8463b8f66359fad663555fe))
* **reword:** Update with new shared API ([3a52d0a](https://github.com/narnaud/git-loom/commit/3a52d0a94e0bbd0729f8a295009d0fcab1412254))
* **update:** Do a fetch before a rebase ([dd8adbc](https://github.com/narnaud/git-loom/commit/dd8adbc02dc55c8b9acf42d103931cfa52b42cd8))


### Tests

* Refactor tests for better readability ([c140647](https://github.com/narnaud/git-loom/commit/c140647a6eddb5040bd5ccea293f19965a78b510))


### Other

* **claude:** Update CLAUDE.md ([b9bf8fc](https://github.com/narnaud/git-loom/commit/b9bf8fc570f22467b9a55c4e7c90ad3c3254577d))
* Reformat ([218f434](https://github.com/narnaud/git-loom/commit/218f4340390788975c4458b3f59d2e37b45c2ff7))

## [0.3.0](https://github.com/narnaud/git-loom/compare/v0.2.0...v0.3.0) (2026-02-13)


### Features ✨

* Add resolve method to resolve hash or shortid ([9b4c62e](https://github.com/narnaud/git-loom/commit/9b4c62e3ac2f00fcc32d7cc005416d4212ce421f))
* **rebase:** Add an internal sequence editor ([7cf44e3](https://github.com/narnaud/git-loom/commit/7cf44e39edc34df0f19626959f5ae5862e331fe4))
* **reword:** Add the reword command ([7fd4495](https://github.com/narnaud/git-loom/commit/7fd449565b7e2cce9508a6a8d4a2f56824ad1831))
* **reword:** Ask new branch name if not provided ([64b5165](https://github.com/narnaud/git-loom/commit/64b5165d1ae81e7aebba2ccec4749d4487b2b535))
* **reword:** Hide git output, except in case of error ([2ebe007](https://github.com/narnaud/git-loom/commit/2ebe007dcbbcf46528ab4fee66319fb35bc8aa9e))
* **shortid:** Branch name can be used instead of shortid ([091ea79](https://github.com/narnaud/git-loom/commit/091ea795abc29cde3661c990e48309548baea5db))


### Bug Fixes 🐞

* **status:** Fix display of loose commits with feature branch ([3f92239](https://github.com/narnaud/git-loom/commit/3f92239623453eb0d8104abcfca16ed48cbb3621))
* **status:** Handle co-located branch ([07cb8f1](https://github.com/narnaud/git-loom/commit/07cb8f1fa1c14e19cc7586d90e85a6d18496de07))
* Use shell-escape crate to escape path ([4771b60](https://github.com/narnaud/git-loom/commit/4771b609a35900500f3bb1d97fc6cd45aa4cdb74))
* Validate hash in rebase ([d4dea94](https://github.com/narnaud/git-loom/commit/d4dea940c12bbd27cde158e91f97ffa805dfff80))


### Documentation

* **reword:** Add specification for reword ([d536544](https://github.com/narnaud/git-loom/commit/d53654454c142c3b0d151087c4b3b08b1ca2767f))
* Update following new development ([d815376](https://github.com/narnaud/git-loom/commit/d815376c8e6f6a8b31a272a2997d2b01f3fb3348))
* Update specifications ([ebfc98b](https://github.com/narnaud/git-loom/commit/ebfc98ba085428fb6ed6ab132e0082af08d95100))


### Changes

* Add git_branch command ([d99b1dd](https://github.com/narnaud/git-loom/commit/d99b1ddf558a0861158ac9cddc77cc793c045e99))
* Extract `collect_entities` for reusability ([668a8d0](https://github.com/narnaud/git-loom/commit/668a8d05aa809be5a66358c3a91e278c68c1a61e))
* Extract git commands into their own module ([5e1cf9a](https://github.com/narnaud/git-loom/commit/5e1cf9a916f154662a45299af7765520749f94fd))
* Improve git rebase algorithm for Edit action ([2b02584](https://github.com/narnaud/git-loom/commit/2b025845e012e690aa8cc0fce22d462f1bf60ee1))
* **rebase:** Use json to pass actions for the rebase todo ([36e2a1a](https://github.com/narnaud/git-loom/commit/36e2a1a304c7a5382f31d75220536e9d461373be))


### Tests

* Add more helpers to simplify tests ([0c1d6eb](https://github.com/narnaud/git-loom/commit/0c1d6eb83a0dd8890a35009bf4c50f9b9ec733d4))


### Other

* **claude:** Update CLAUDE.md based on last development ([a40dfae](https://github.com/narnaud/git-loom/commit/a40dfae9553a28c964ab167b5d5ff3e330027de4))
* Reformat code ([42119a7](https://github.com/narnaud/git-loom/commit/42119a7525e8f1c0910db1fdf83b3cf0c16f5564))

## [0.2.0](https://github.com/narnaud/git-loom/compare/v0.1.0...v0.2.0) (2026-02-09)


### Features ✨

* **log:** Handle upstream ahead ([738ed62](https://github.com/narnaud/git-loom/commit/738ed626d15d0d909dab5697dee8b98ff78c6f2f))
* **log:** Implement log command ([3570e3e](https://github.com/narnaud/git-loom/commit/3570e3ee4354d106759787de2f26cc7a48b472ff))
* **shortid:** Compute and display shortids ([fb31236](https://github.com/narnaud/git-loom/commit/fb312369f115b25a23a19fa11baf8e18b71cf62e))
* **shortid:** Update computation again to keep them visually distinct ([2229275](https://github.com/narnaud/git-loom/commit/2229275890aafc9079c6e8bad3ba6cad6444c7f7))
* **status:** Add colors for better reading ([a0f5799](https://github.com/narnaud/git-loom/commit/a0f5799c5d429936841cd1fac72323cfdbf11cf5))
* **status:** Rename log command into status ([498d063](https://github.com/narnaud/git-loom/commit/498d06338f3004599cbeab83856060f4446a800f))


### Bug Fixes 🐞

* **log:** Fix how loose commits are displayed ([37df668](https://github.com/narnaud/git-loom/commit/37df668f5bbf100b41e15bde85ed7db39c792133))
* **status:** Better handling of errors ([7020a06](https://github.com/narnaud/git-loom/commit/7020a06e257458ae98667d9623c9f9a95d90eca8))
* **status:** Don't recompute hash ([359f70a](https://github.com/narnaud/git-loom/commit/359f70a9e8bfa92da4b099aaa2aae45f04d3a28f))
* **status:** Use chrono to extract date, add MSRV ([a66b669](https://github.com/narnaud/git-loom/commit/a66b6692f7a2da3fca7bd77ad5e8603a53d51e88))


### Performance Improvements ⚡

* **status:** Some performance improvements, better idiomatic rust ([25a9f05](https://github.com/narnaud/git-loom/commit/25a9f0567f2513c611fe7167e4b08e3edcc77987))


### Documentation

* Add README and LICENSE files ([fa21580](https://github.com/narnaud/git-loom/commit/fa21580509b830b7780d719ae5b68e734464a57f))
* Add specification for the log command ([55269f8](https://github.com/narnaud/git-loom/commit/55269f86cd6ba1f0f42e9006339006d2653a841d))
* **shortid:** Add specification for the shortid ([51ecd0f](https://github.com/narnaud/git-loom/commit/51ecd0fe0c37d44263b0acd62254f8c9f035fca7))
* update README file ([cd0253b](https://github.com/narnaud/git-loom/commit/cd0253bcb783a2685a9f20acb452c664718ca9cf))


### Changes

* **shortid:** Improve collision algorithm, to keep 2 letters ([ec45aa1](https://github.com/narnaud/git-loom/commit/ec45aa118cca8fd32218b134581cafd42fffb3a0))


### Tests

* **log:** Add unit tests for the git extraction ([5a6da20](https://github.com/narnaud/git-loom/commit/5a6da20fddd28a9793557354a3c9e2ef0dc2959d))
* **log:** Add unit tests for the graph ([b19156e](https://github.com/narnaud/git-loom/commit/b19156e1c51f0ffe7f745bed78d3b40d199bbd6f))


### Other

* Add pre-commit ([a7d6844](https://github.com/narnaud/git-loom/commit/a7d684461a7e9702f0e9a45a4c9fef8c3136a315))
* Add release-please actions ([48c7996](https://github.com/narnaud/git-loom/commit/48c79966e5d849781c885d1ea085cac3801e94fb))
* **claude:** Add Claude settings ([94e93bc](https://github.com/narnaud/git-loom/commit/94e93bcd978e36f3c9e9ca757e1199bb0bde0e26))
* **claude:** Add CLAUDE.md file ([3e1e427](https://github.com/narnaud/git-loom/commit/3e1e427080ab3521eca4c0344873e9d8ede24465))
* **claude:** Add code-reviewer agent ([1a6ffdc](https://github.com/narnaud/git-loom/commit/1a6ffdc415ff8db4019ce3ca83992e31a656e752))
