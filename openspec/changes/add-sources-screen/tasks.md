## 1. One update

- [ ] 1.1 Join the steps in an update use case, skipping those with nothing to do, with tests for nothing to do, new songs only, and no home chosen
- [ ] 1.2 Report progress per step and stop on request, with a test that finished work is kept and the next update continues from it

## 2. Waiting changes

- [ ] 2.1 Store waiting changes, with a test that they survive closing and opening the library
- [ ] 2.2 Write a new playlist with its songs in order in one batch, for both kinds of home, with tests on fixture homes
- [ ] 2.3 Approve chosen changes, with tests for success, a home that cannot be written now, a target that has gone, and a failure partway

## 3. Screen

- [ ] 3.1 Show the steps of the update with their counts and dates, in plain words, with state tests for up to date, running, stopped and failed
- [ ] 3.2 Show waiting changes with Approve and Discard, and the reason when the home cannot be written
- [ ] 3.3 Show, add and remove playlists that teach, through the existing use cases
- [ ] 3.4 Choose a home when there is none, with a test that the rest of the screen still works without one
- [ ] 3.5 Move creating a playlist to the queue, and remove the job buttons and the playlists panel

## 4. Check

- [ ] 4.1 Run the full test suite and compare with the design on a copy of the library
- [ ] 4.2 With the user, approve one change to a copy of their home library, and confirm it in their DJ app
